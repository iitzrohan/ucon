/*
 * Native Apple IOUSBHost.framework Bulk-Only Transport (BOT) backend for macOS.
 *
 * Architecture on modern macOS (Sequoia / Tahoe / Apple Silicon):
 *   1. When JieLi BR23 UBOOT (`4c4a:2342`) connects, macOS binds
 *      `IOUSBMassStorageDriver` exclusively to Interface 0.
 *   2. macOS System Policy / TCC also checks `kTCCServiceSystemPolicyRemovableVolumes`
 *      when opening a Mass Storage `IOUSBHostInterface`. Processes spawned via
 *      `osascript ... with administrator privileges` have `auid = -1`, so `tccd`
 *      cannot prompt the interactive GUI user for them.
 *   3. Therefore we split the operation cleanly along Apple's security boundary:
 *      - `cyclone_macos_detach_mass_storage()` runs briefly as root (via `osascript`
 *        Touch ID or `sudo`) and uses Apple's documented
 *        `IOUSBDeviceInterface650::SetConfigurationV2(dev, 1, false, false)` (with
 *        `IOUSBHostObjectInitOptionsDeviceCapture` + `IOUSBHostObjectDestroyOptionsDeviceSurrender`
 *        fallback) to terminate `IOUSBMassStorageDriver` and leave a fresh, unmatched
 *        `IOUSBHostInterface@0`.
 *      - `cyclone_macos_uboot_open()` then runs directly inside `ucon.app`
 *        (the user's live Aqua GUI session, `auid = 501`), opens `IOUSBHostInterface`
 *        and its Bulk-IN / Bulk-OUT `IOUSBHostPipe` handles cleanly, and runs the
 *        entire BR23 probe / backup / flash in-process with live progress streaming.
 */

#import <Foundation/Foundation.h>
#import <IOKit/IOCFPlugIn.h>
#import <IOKit/IOKitLib.h>
#import <IOKit/IOReturn.h>
#import <IOKit/usb/IOUSBLib.h>
#import <IOUSBHost/IOUSBHost.h>

#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>

#define CYCLONE_UBOOT_OK          0
#define CYCLONE_UBOOT_NOT_FOUND  -1
#define CYCLONE_UBOOT_PERM       -2
#define CYCLONE_UBOOT_ERR        -3

#define USB_MSC_CLASS            0x08
#define USB_MSC_SUBCLASS         0x06
#define USB_BOT_PROTOCOL         0x50
#define USB_ENDPOINT_TYPE_BULK   0x02

@interface CycloneMacosUbootSession : NSObject
@property(nonatomic, strong) IOUSBHostInterface *hostIntf;
@property(nonatomic, strong) IOUSBHostPipe *pipeIn;
@property(nonatomic, strong) IOUSBHostPipe *pipeOut;
@end

@implementation CycloneMacosUbootSession
@end

static void set_err(char *buf, size_t cap, const char *fmt, ...) {
    if (!buf || cap == 0) return;
    va_list ap;
    va_start(ap, fmt);
    vsnprintf(buf, cap, fmt, ap);
    va_end(ap);
}

static void set_nserr(char *buf, size_t cap, const char *context, NSError *err) {
    if (!err) {
        set_err(buf, cap, "%s: unknown error", context);
        return;
    }
    NSString *desc = err.localizedDescription ?: @"unknown";
    NSString *reason = err.localizedFailureReason;
    NSError *under = err.userInfo[NSUnderlyingErrorKey];
    if (reason && under) {
        set_err(buf, cap, "%s: %s — %s (0x%08x; underlying 0x%08x %s)",
                context,
                desc.UTF8String,
                reason.UTF8String,
                (uint32_t)err.code,
                (uint32_t)under.code,
                (under.localizedDescription ?: @"").UTF8String);
    } else if (reason) {
        set_err(buf, cap, "%s: %s — %s (0x%08x)",
                context,
                desc.UTF8String,
                reason.UTF8String,
                (uint32_t)err.code);
    } else {
        set_err(buf, cap, "%s: %s (0x%08x)",
                context,
                desc.UTF8String,
                (uint32_t)err.code);
    }
}

static uint64_t registry_id_of(io_service_t svc) {
    uint64_t rid = 0;
    if (svc != IO_OBJECT_NULL) {
        IORegistryEntryGetRegistryEntryID(svc, &rid);
    }
    return rid;
}

static int get_int_prop(io_service_t svc, CFStringRef key, int fallback) {
    CFTypeRef ref = IORegistryEntryCreateCFProperty(svc, key, kCFAllocatorDefault, 0);
    if (!ref) return fallback;
    int val = fallback;
    if (CFGetTypeID(ref) == CFNumberGetTypeID()) {
        CFNumberGetValue((CFNumberRef)ref, kCFNumberIntType, &val);
    }
    CFRelease(ref);
    return val;
}

static io_service_t find_usb_host_device(uint16_t vid, uint16_t pid) {
    CFMutableDictionaryRef match = [IOUSBHostDevice createMatchingDictionaryWithVendorID:@(vid)
                                                                               productID:@(pid)
                                                                               bcdDevice:nil
                                                                             deviceClass:nil
                                                                          deviceSubclass:nil
                                                                        deviceProtocol:nil
                                                                                 speed:nil
                                                                        productIDArray:nil];
    if (!match) return IO_OBJECT_NULL;
    return IOServiceGetMatchingService(kIOMainPortDefault, match);
}

/*
 * Finds a child `IOUSBHostInterface` under `devSvc` (works even when the
 * interface was created with `matchInterfaces:NO` / `startInterfaceMatching=false`
 * and is therefore unregistered). Caller must `IOObjectRelease` the result.
 */
static io_service_t find_child_bot_interface(io_service_t devSvc, uint64_t skipEntryId, uint64_t *outId) {
    io_iterator_t iter = IO_OBJECT_NULL;
    if (IORegistryEntryGetChildIterator(devSvc, kIOServicePlane, &iter) != KERN_SUCCESS) {
        return IO_OBJECT_NULL;
    }

    io_service_t found = IO_OBJECT_NULL;
    io_service_t fallback = IO_OBJECT_NULL;
    uint64_t fallbackId = 0;

    io_service_t child;
    while ((child = IOIteratorNext(iter)) != IO_OBJECT_NULL) {
        if (IOObjectConformsTo(child, "IOUSBHostInterface")) {
            uint64_t cid = registry_id_of(child);
            if (skipEntryId != 0 && cid == skipEntryId) {
                IOObjectRelease(child);
                continue;
            }
            int cls = get_int_prop(child, CFSTR("bInterfaceClass"), -1);
            int sub = get_int_prop(child, CFSTR("bInterfaceSubClass"), -1);
            int proto = get_int_prop(child, CFSTR("bInterfaceProtocol"), -1);
            if (cls == USB_MSC_CLASS && sub == USB_MSC_SUBCLASS && proto == USB_BOT_PROTOCOL) {
                found = child;
                if (outId) *outId = cid;
                break;
            }
            if (fallback == IO_OBJECT_NULL) {
                fallback = child;
                fallbackId = cid;
                continue;
            }
        }
        IOObjectRelease(child);
    }
    IOObjectRelease(iter);

    if (found != IO_OBJECT_NULL) {
        if (fallback != IO_OBJECT_NULL) IOObjectRelease(fallback);
        return found;
    }
    if (fallback != IO_OBJECT_NULL && outId) {
        *outId = fallbackId;
    }
    return fallback;
}

static BOOL has_mass_storage_driver_child(io_service_t intfSvc) {
    if (intfSvc == IO_OBJECT_NULL) return NO;
    io_iterator_t iter = IO_OBJECT_NULL;
    if (IORegistryEntryGetChildIterator(intfSvc, kIOServicePlane, &iter) != KERN_SUCCESS) {
        return NO;
    }
    BOOL matched = NO;
    io_service_t child;
    while ((child = IOIteratorNext(iter)) != IO_OBJECT_NULL) {
        if (IOObjectConformsTo(child, "IOUSBMassStorageInterfaceNub")
            || IOObjectConformsTo(child, "IOUSBMassStorageDriverNub")
            || IOObjectConformsTo(child, "IOUSBMassStorageDriver")) {
            matched = YES;
        }
        IOObjectRelease(child);
        if (matched) break;
    }
    IOObjectRelease(iter);
    return matched;
}

static BOOL open_pipes_from_interface(
    IOUSBHostInterface *hostIntf,
    IOUSBHostPipe **outPipeIn,
    IOUSBHostPipe **outPipeOut,
    char *err_buf,
    size_t err_cap
) {
    const IOUSBConfigurationDescriptor *cfgDesc = hostIntf.configurationDescriptor;
    const IOUSBInterfaceDescriptor *intfDesc = hostIntf.interfaceDescriptor;
    if (!cfgDesc || !intfDesc) {
        set_err(err_buf, err_cap, "IOUSBHostInterface returned null descriptors");
        return NO;
    }

    uint8_t epIn = 0;
    uint8_t epOut = 0;
    const IOUSBEndpointDescriptor *ep = NULL;
    while ((ep = IOUSBGetNextEndpointDescriptor(cfgDesc, intfDesc, (const IOUSBDescriptorHeader *)ep)) != NULL) {
        uint8_t xferType = ep->bmAttributes & 0x03;
        if (xferType == USB_ENDPOINT_TYPE_BULK) {
            if ((ep->bEndpointAddress & 0x80) != 0) {
                if (epIn == 0) epIn = ep->bEndpointAddress;
            } else {
                if (epOut == 0) epOut = ep->bEndpointAddress;
            }
        }
    }

    if (epIn == 0 || epOut == 0) {
        set_err(err_buf, err_cap, "no Bulk IN/OUT endpoints found on BOT interface (in=0x%02x out=0x%02x)", epIn, epOut);
        return NO;
    }

    NSError *err = nil;
    IOUSBHostPipe *pipeIn = [hostIntf copyPipeWithAddress:epIn error:&err];
    if (!pipeIn) {
        set_nserr(err_buf, err_cap, "copyPipeWithAddress(IN) failed", err);
        return NO;
    }

    err = nil;
    IOUSBHostPipe *pipeOut = [hostIntf copyPipeWithAddress:epOut error:&err];
    if (!pipeOut) {
        set_nserr(err_buf, err_cap, "copyPipeWithAddress(OUT) failed", err);
        return NO;
    }

    /*
     * Synchronize host xHCI and JieLi BR23 ROM DATA0/DATA1 toggles after
     * detaching IOUSBMassStorageDriver (which previously exchanged SCSI packets
     * on these endpoints). Clear-stall issues CLEAR_FEATURE(ENDPOINT_HALT) on
     * both endpoints, resetting toggles to DATA0 on both ends.
     */
    (void)[pipeOut clearStallWithError:nil];
    (void)[pipeIn clearStallWithError:nil];

    *outPipeIn = pipeIn;
    *outPipeOut = pipeOut;
    return YES;
}

/*
 * Detaches macOS `IOUSBMassStorageDriver` from the target USB device (requires root)
 * and leaves a fresh, unmatched `IOUSBHostInterface@0` ready for user-space opening.
 */
int cyclone_macos_detach_mass_storage(
    uint16_t vid,
    uint16_t pid,
    char *err_buf,
    size_t err_cap
) {
    @autoreleasepool {
        if (geteuid() != 0) {
            set_err(err_buf, err_cap, "detaching macOS Mass Storage requires administrator privileges");
            return CYCLONE_UBOOT_PERM;
        }

        io_service_t devSvc = find_usb_host_device(vid, pid);
        if (devSvc == IO_OBJECT_NULL) {
            set_err(err_buf, err_cap, "no USB device matching %04x:%04x", vid, pid);
            return CYCLONE_UBOOT_NOT_FOUND;
        }

        uint64_t prevIntfId = 0;
        io_service_t curIntf = find_child_bot_interface(devSvc, 0, &prevIntfId);
        if (curIntf != IO_OBJECT_NULL) {
            BOOL hasDriver = has_mass_storage_driver_child(curIntf);
            IOObjectRelease(curIntf);
            if (!hasDriver) {
                IOObjectRelease(devSvc);
                return CYCLONE_UBOOT_OK;
            }
        }

        /*
         * Strategy 1: Apple's documented IOUSBDeviceInterface650::SetConfigurationV2
         * with startInterfaceMatching=false. Tears down IOUSBMassStorageDriver and
         * re-instantiates IOUSBHostInterface@0 without matching kernel drivers or
         * resetting the device on close.
         */
        BOOL detached = NO;
        char strat1Err[256] = {0};

        IOCFPlugInInterface **plug = NULL;
        SInt32 score = 0;
        kern_return_t kr = IOCreatePlugInInterfaceForService(
            devSvc, kIOUSBDeviceUserClientTypeID, kIOCFPlugInInterfaceID, &plug, &score);
        if (kr == KERN_SUCCESS && plug) {
            IOUSBDeviceInterface650 **dev = NULL;
            HRESULT hr = (*plug)->QueryInterface(
                plug, CFUUIDGetUUIDBytes(kIOUSBDeviceInterfaceID650), (LPVOID *)&dev);
            IODestroyPlugInInterface(plug);
            if (hr == 0 && dev) {
                IOReturn ret = (*dev)->USBDeviceOpenSeize(dev);
                if (ret != kIOReturnSuccess) {
                    ret = (*dev)->USBDeviceOpen(dev);
                }
                if (ret == kIOReturnSuccess) {
                    /*
                     * Always transition 0 -> 1 with startInterfaceMatching=false:
                     * calling SetConfigurationV2(1) while already in config 1 is a
                     * kernel no-op on macOS and leaves IOUSBMassStorageDriver bound.
                     * The subsequent clearStallWithError calls on Bulk OUT/IN resync
                     * BR23's DATA0/DATA1 toggles cleanly.
                     */
                    (void)(*dev)->SetConfigurationV2(dev, 0, false, false);
                    usleep(200000);
                    ret = (*dev)->SetConfigurationV2(dev, 1, false, false);
                    (*dev)->USBDeviceClose(dev);
                    if (ret == kIOReturnSuccess) {
                        detached = YES;
                    } else {
                        snprintf(strat1Err, sizeof(strat1Err),
                                 "SetConfigurationV2(1, match=false) returned 0x%08x", (uint32_t)ret);
                    }
                } else {
                    snprintf(strat1Err, sizeof(strat1Err),
                             "USBDeviceOpenSeize returned 0x%08x", (uint32_t)ret);
                }
                (*dev)->Release(dev);
            } else {
                snprintf(strat1Err, sizeof(strat1Err), "QueryInterface(650) failed (hr=0x%08x)", (uint32_t)hr);
            }
        } else {
            snprintf(strat1Err, sizeof(strat1Err), "IOCreatePlugInInterfaceForService returned 0x%08x", (uint32_t)kr);
        }

        /*
         * Strategy 2 (fallback): IOUSBHostDevice capture + configureWithValue(1, matchInterfaces:NO)
         * + destroyWithOptions(IOUSBHostObjectDestroyOptionsDeviceSurrender) so drivers
         * are not re-matched when the helper exits.
         */
        if (!detached) {
            NSError *err = nil;
            IOUSBHostDevice *hostDev = [[IOUSBHostDevice alloc]
                initWithIOService:devSvc
                          options:IOUSBHostObjectInitOptionsDeviceCapture
                            queue:nil
                            error:&err
                  interestHandler:nil];
            if (!hostDev) {
                IOObjectRelease(devSvc);
                set_err(err_buf, err_cap, "%s; IOUSBHostDevice fallback failed: %s (0x%08x)",
                        strat1Err,
                        err ? err.localizedDescription.UTF8String : "unknown",
                        err ? (uint32_t)err.code : 0);
                return CYCLONE_UBOOT_ERR;
            }

            NSError *cfgErr = nil;
            BOOL ok = [hostDev configureWithValue:1 matchInterfaces:NO error:&cfgErr];
            if (!ok) {
                [hostDev destroy];
                IOObjectRelease(devSvc);
                set_err(err_buf, err_cap, "%s; configureWithValue(1, matchInterfaces:NO) failed: %s (0x%08x)",
                        strat1Err,
                        cfgErr ? cfgErr.localizedDescription.UTF8String : "unknown",
                        cfgErr ? (uint32_t)cfgErr.code : 0);
                return CYCLONE_UBOOT_ERR;
            }
            [hostDev destroyWithOptions:IOUSBHostObjectDestroyOptionsDeviceSurrender];
            detached = YES;
        }

        /* Wait up to 2.5s for the fresh unmatched IOUSBHostInterface child to appear. */
        BOOL ready = NO;
        BOOL driverReattached = NO;
        for (int attempt = 0; attempt < 50; attempt++) {
            uint64_t skip = (attempt < 15) ? prevIntfId : 0;
            io_service_t intfSvc = find_child_bot_interface(devSvc, skip, NULL);
            if (intfSvc != IO_OBJECT_NULL) {
                BOOL hasDriver = has_mass_storage_driver_child(intfSvc);
                IOObjectRelease(intfSvc);
                if (!hasDriver) {
                    ready = YES;
                    break;
                }
                driverReattached = YES;
            }
            usleep(50000);
        }

        IOObjectRelease(devSvc);

        if (!ready) {
            set_err(err_buf, err_cap, "%s",
                    driverReattached
                        ? "IOUSBMassStorageDriver re-attached to BR23 interface after SetConfigurationV2"
                        : "fresh unmatched IOUSBHostInterface did not appear after SetConfigurationV2");
            return CYCLONE_UBOOT_ERR;
        }
        return CYCLONE_UBOOT_OK;
    }
}

int cyclone_macos_uboot_open(
    uint16_t vid,
    uint16_t pid,
    void **out_handle,
    char *err_buf,
    size_t err_cap
) {
    if (!out_handle) return CYCLONE_UBOOT_ERR;
    *out_handle = NULL;

    @autoreleasepool {
        io_service_t devSvc = find_usb_host_device(vid, pid);
        if (devSvc == IO_OBJECT_NULL) {
            set_err(err_buf, err_cap, "no USB device matching %04x:%04x", vid, pid);
            return CYCLONE_UBOOT_NOT_FOUND;
        }

        io_service_t intfSvc = find_child_bot_interface(devSvc, 0, NULL);
        BOOL driverBound = (intfSvc == IO_OBJECT_NULL) || has_mass_storage_driver_child(intfSvc);

        if (driverBound) {
            if (intfSvc != IO_OBJECT_NULL) {
                IOObjectRelease(intfSvc);
                intfSvc = IO_OBJECT_NULL;
            }
            if (geteuid() != 0) {
                IOObjectRelease(devSvc);
                set_err(err_buf, err_cap, "IOUSBMassStorageDriver holds BR23 interface 0");
                return CYCLONE_UBOOT_PERM;
            }
            IOObjectRelease(devSvc);
            int drc = cyclone_macos_detach_mass_storage(vid, pid, err_buf, err_cap);
            if (drc != CYCLONE_UBOOT_OK) {
                return drc;
            }
            devSvc = find_usb_host_device(vid, pid);
            if (devSvc == IO_OBJECT_NULL) {
                set_err(err_buf, err_cap, "USB device disappeared after Mass Storage detach");
                return CYCLONE_UBOOT_NOT_FOUND;
            }
            intfSvc = find_child_bot_interface(devSvc, 0, NULL);
        }

        if (intfSvc == IO_OBJECT_NULL) {
            IOObjectRelease(devSvc);
            set_err(err_buf, err_cap, "no child IOUSBHostInterface found on %04x:%04x", vid, pid);
            return CYCLONE_UBOOT_ERR;
        }

        /* Open IOUSBHostInterface inside the current Aqua session (with brief settle retries). */
        IOUSBHostInterface *hostIntf = nil;
        NSError *lastErr = nil;
        for (int attempt = 0; attempt < 15; attempt++) {
            NSError *ierr = nil;
            hostIntf = [[IOUSBHostInterface alloc]
                initWithIOService:intfSvc
                          options:IOUSBHostObjectInitOptionsNone
                            queue:nil
                            error:&ierr
                  interestHandler:nil];
            if (hostIntf) break;
            lastErr = ierr;
            usleep(60000);
        }

        IOObjectRelease(intfSvc);
        IOObjectRelease(devSvc);

        if (!hostIntf) {
            set_nserr(err_buf, err_cap, "open BOT IOUSBHostInterface failed", lastErr);
            return CYCLONE_UBOOT_ERR;
        }

        IOUSBHostPipe *pipeIn = nil;
        IOUSBHostPipe *pipeOut = nil;
        if (!open_pipes_from_interface(hostIntf, &pipeIn, &pipeOut, err_buf, err_cap)) {
            [hostIntf destroy];
            return CYCLONE_UBOOT_ERR;
        }

        CycloneMacosUbootSession *sess = [[CycloneMacosUbootSession alloc] init];
        sess.hostIntf = hostIntf;
        sess.pipeIn = pipeIn;
        sess.pipeOut = pipeOut;
        *out_handle = (void *)CFBridgingRetain(sess);
        return CYCLONE_UBOOT_OK;
    }
}

int cyclone_macos_uboot_bulk_write(
    void *handle,
    const uint8_t *data,
    size_t len,
    uint32_t timeout_ms,
    char *err_buf,
    size_t err_cap
) {
    if (!handle) {
        set_err(err_buf, err_cap, "null macOS UBOOT handle");
        return -1;
    }
    @autoreleasepool {
        CycloneMacosUbootSession *sess = (__bridge CycloneMacosUbootSession *)handle;
        NSMutableData *buf = (len > 0 && data != NULL)
            ? [NSMutableData dataWithBytes:data length:len]
            : nil;
        NSUInteger transferred = 0;
        NSError *err = nil;
        NSTimeInterval timeoutSec = (double)timeout_ms / 1000.0;
        BOOL ok = [sess.pipeOut sendIORequestWithData:buf
                                     bytesTransferred:&transferred
                                    completionTimeout:timeoutSec
                                                error:&err];
        if (!ok) {
            uint32_t code = err ? (uint32_t)err.code : 0;
            if (code == 0xE000404F /* kIOUSBPipeStalled */) {
                [sess.pipeOut clearStallWithError:nil];
            }
            set_nserr(err_buf, err_cap, "bulk OUT failed", err);
            return -1;
        }
        return (int)transferred;
    }
}

int cyclone_macos_uboot_bulk_read(
    void *handle,
    uint8_t *out_data,
    size_t max_len,
    uint32_t timeout_ms,
    char *err_buf,
    size_t err_cap
) {
    if (!handle || !out_data) {
        set_err(err_buf, err_cap, "invalid macOS UBOOT read arguments");
        return -1;
    }
    @autoreleasepool {
        CycloneMacosUbootSession *sess = (__bridge CycloneMacosUbootSession *)handle;
        NSMutableData *buf = [NSMutableData dataWithLength:max_len];
        NSUInteger transferred = 0;
        NSError *err = nil;
        NSTimeInterval timeoutSec = (double)timeout_ms / 1000.0;
        BOOL ok = [sess.pipeIn sendIORequestWithData:buf
                                    bytesTransferred:&transferred
                                   completionTimeout:timeoutSec
                                               error:&err];
        if (!ok) {
            uint32_t code = err ? (uint32_t)err.code : 0;
            /* Short bulk IN packets can report kIOReturnUnderrun with valid bytes. */
            if (code == (uint32_t)kIOReturnUnderrun && transferred > 0) {
                if (transferred > max_len) transferred = max_len;
                memcpy(out_data, buf.bytes, transferred);
                return (int)transferred;
            }
            if (code == 0xE000404F /* kIOUSBPipeStalled */) {
                [sess.pipeIn clearStallWithError:nil];
            }
            set_nserr(err_buf, err_cap, "bulk IN failed", err);
            return -1;
        }
        if (transferred > max_len) transferred = max_len;
        if (transferred > 0) {
            memcpy(out_data, buf.bytes, transferred);
        }
        return (int)transferred;
    }
}

void cyclone_macos_uboot_close(void *handle) {
    if (!handle) return;
    @autoreleasepool {
        CycloneMacosUbootSession *sess = (CycloneMacosUbootSession *)CFBridgingRelease(handle);
        sess.pipeIn = nil;
        sess.pipeOut = nil;
        if (sess.hostIntf) {
            [sess.hostIntf destroy];
            sess.hostIntf = nil;
        }
    }
}
