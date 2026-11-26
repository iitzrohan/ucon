/*
 * Native Apple IOHIDManager transport for USB & Bluetooth HID controllers on macOS.
 *
 * Key design guarantees:
 * 1. Scoped IOHIDManagerSetDeviceMatchingMultiple (GamePad 0x01:0x05, Joystick 0x01:0x04,
 *    Multi-axis 0x01:0x08, Vendor Config 0xFFF0) — NEVER touches keyboards or mice, so macOS
 *    never requires kTCCServiceListenEvent (Input Monitoring) permission.
 * 2. Non-exclusive open (kIOHIDOptionsTypeNone), so macOS GameController.framework and Steam
 *    continue receiving full gamepad input simultaneously.
 * 3. Per-instance IORegistryEntryID (uint64_t) addressing so multiple identical controllers
 *    (even with identical VID:PID and blank serials) are distinguished and opened independently.
 * 4. Supports both raw report streaming (Cyclone 2 0xFFF0, DS4, DualSense) AND Apple-parsed
 *    HID element value streaming (Generic HID Gamepad fallback for 8BitDo, Xbox, Switch Pro, etc.).
 */

#import <CoreFoundation/CoreFoundation.h>
#import <Foundation/Foundation.h>
#import <IOKit/IOKitLib.h>
#import <IOKit/IOReturn.h>
#import <IOKit/hid/IOHIDDevice.h>
#import <IOKit/hid/IOHIDElement.h>
#import <IOKit/hid/IOHIDKeys.h>
#import <IOKit/hid/IOHIDManager.h>
#import <IOKit/hid/IOHIDUsageTables.h>
#import <IOKit/hid/IOHIDValue.h>

#include <errno.h>
#include <pthread.h>
#include <stdarg.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#define UCON_HID_OK           0
#define UCON_HID_TIMEOUT     -1
#define UCON_HID_DISCONNECT  -2
#define UCON_HID_NOT_FOUND   -3
#define UCON_HID_ERR         -4

#define HID_RING_CAP            256
#define HID_MAX_REPORT_BYTES    512

typedef struct {
    uint64_t registry_id;
    uint16_t vid;
    uint16_t pid;
    uint16_t bcd_device;
    uint16_t primary_usage_page;
    uint16_t primary_usage;
    uint32_t location_id;
    uint8_t  has_vendor_fff0;
    uint8_t  is_bluetooth;
    char     transport[32];
    char     product[128];
    char     manufacturer[128];
    char     serial[128];
} UconMacosHidInfo;

typedef struct {
    uint8_t  lx;
    uint8_t  ly;
    uint8_t  rx;
    uint8_t  ry;
    uint8_t  lt;
    uint8_t  rt;
    uint8_t  hat; /* 0..7 = N..NW, 8 = Neutral */
    uint8_t  disconnected;
    uint32_t buttons; /* bit (n-1) = HID button n (1..32) */
    uint64_t seq;
} UconMacosGamepadSnapshot;

typedef struct {
    uint16_t len;
    uint8_t  data[HID_MAX_REPORT_BYTES];
} HidPacketSlot;

typedef struct {
    IOHIDManagerRef mgr;
    IOHIDDeviceRef  dev;
    CFRunLoopRef    run_loop;
    pthread_t       thread;
    bool            thread_started;
    bool            element_mode;

    pthread_mutex_t lock;
    pthread_cond_t  cond;
    bool            ready;
    bool            disconnected;
    bool            closing;

    uint8_t         in_buf[HID_MAX_REPORT_BYTES];
    uint8_t         filter_ids[16];
    size_t          filter_count;

    HidPacketSlot   ring[HID_RING_CAP];
    size_t          head;
    size_t          tail;
    size_t          count;

    UconMacosGamepadSnapshot snapshot;
    UconMacosHidInfo info;
} UconMacosHidHandle;

static void set_err(char *buf, size_t cap, const char *fmt, ...) {
    if (!buf || cap == 0) return;
    va_list ap;
    va_start(ap, fmt);
    vsnprintf(buf, cap, fmt, ap);
    va_end(ap);
}

static int get_hid_int_prop(IOHIDDeviceRef dev, CFStringRef key, int fallback) {
    CFTypeRef ref = IOHIDDeviceGetProperty(dev, key);
    if (!ref || CFGetTypeID(ref) != CFNumberGetTypeID()) return fallback;
    int val = fallback;
    CFNumberGetValue((CFNumberRef)ref, kCFNumberIntType, &val);
    return val;
}

static void get_hid_str_prop(IOHIDDeviceRef dev, CFStringRef key, char *out, size_t cap) {
    if (!out || cap == 0) return;
    out[0] = '\0';
    CFTypeRef ref = IOHIDDeviceGetProperty(dev, key);
    if (!ref || CFGetTypeID(ref) != CFStringGetTypeID()) return;
    CFStringGetCString((CFStringRef)ref, out, (CFIndex)cap, kCFStringEncodingUTF8);
}

static bool hid_device_has_usage_page(IOHIDDeviceRef dev, uint16_t target_page) {
    int primary = get_hid_int_prop(dev, CFSTR(kIOHIDPrimaryUsagePageKey), 0);
    if (primary == (int)target_page) return true;

    CFTypeRef pairs = IOHIDDeviceGetProperty(dev, CFSTR(kIOHIDDeviceUsagePairsKey));
    if (!pairs || CFGetTypeID(pairs) != CFArrayGetTypeID()) return false;

    CFIndex n = CFArrayGetCount((CFArrayRef)pairs);
    for (CFIndex i = 0; i < n; i++) {
        CFTypeRef item = CFArrayGetValueAtIndex((CFArrayRef)pairs, i);
        if (!item || CFGetTypeID(item) != CFDictionaryGetTypeID()) continue;
        CFTypeRef pageRef = CFDictionaryGetValue((CFDictionaryRef)item, CFSTR(kIOHIDDeviceUsagePageKey));
        if (pageRef && CFGetTypeID(pageRef) == CFNumberGetTypeID()) {
            int page = 0;
            CFNumberGetValue((CFNumberRef)pageRef, kCFNumberIntType, &page);
            if (page == (int)target_page) return true;
        }
    }
    return false;
}

static void fill_hid_info(IOHIDDeviceRef dev, UconMacosHidInfo *out) {
    memset(out, 0, sizeof(*out));
    io_service_t svc = IOHIDDeviceGetService(dev);
    if (svc != IO_OBJECT_NULL) {
        uint64_t reg_id = 0;
        if (IORegistryEntryGetRegistryEntryID(svc, &reg_id) == KERN_SUCCESS) {
            out->registry_id = reg_id;
        }
    }
    out->vid = (uint16_t)get_hid_int_prop(dev, CFSTR(kIOHIDVendorIDKey), 0);
    out->pid = (uint16_t)get_hid_int_prop(dev, CFSTR(kIOHIDProductIDKey), 0);
    out->bcd_device = (uint16_t)get_hid_int_prop(dev, CFSTR(kIOHIDVersionNumberKey), 0);
    out->primary_usage_page = (uint16_t)get_hid_int_prop(dev, CFSTR(kIOHIDPrimaryUsagePageKey), 0);
    out->primary_usage = (uint16_t)get_hid_int_prop(dev, CFSTR(kIOHIDPrimaryUsageKey), 0);
    out->location_id = (uint32_t)get_hid_int_prop(dev, CFSTR(kIOHIDLocationIDKey), 0);
    out->has_vendor_fff0 = hid_device_has_usage_page(dev, 0xFFF0) ? 1 : 0;

    get_hid_str_prop(dev, CFSTR(kIOHIDTransportKey), out->transport, sizeof(out->transport));
    get_hid_str_prop(dev, CFSTR(kIOHIDProductKey), out->product, sizeof(out->product));
    get_hid_str_prop(dev, CFSTR(kIOHIDManufacturerKey), out->manufacturer, sizeof(out->manufacturer));
    get_hid_str_prop(dev, CFSTR(kIOHIDSerialNumberKey), out->serial, sizeof(out->serial));

    out->is_bluetooth = (strncasecmp(out->transport, "Bluetooth", 9) == 0) ? 1 : 0;
}

static NSArray<NSDictionary *> *build_gamepad_matching_array(
    uint16_t target_usage_page,
    uint16_t match_vid,
    uint16_t match_pid
) {
    if (target_usage_page != 0) {
        NSMutableDictionary *d = [NSMutableDictionary dictionary];
        d[@kIOHIDDeviceUsagePageKey] = @(target_usage_page);
        if (match_vid != 0) d[@kIOHIDVendorIDKey] = @(match_vid);
        if (match_pid != 0) d[@kIOHIDProductIDKey] = @(match_pid);
        return @[d];
    }

    NSArray<NSDictionary *> *base = @[
        @{ @kIOHIDDeviceUsagePageKey: @(0x0001), @kIOHIDDeviceUsageKey: @(0x0005) }, /* Game Pad */
        @{ @kIOHIDDeviceUsagePageKey: @(0x0001), @kIOHIDDeviceUsageKey: @(0x0004) }, /* Joystick */
        @{ @kIOHIDDeviceUsagePageKey: @(0x0001), @kIOHIDDeviceUsageKey: @(0x0008) }, /* Multi-axis */
        @{ @kIOHIDDeviceUsagePageKey: @(0xFFF0) },                                   /* Vendor Config */
    ];

    if (match_vid == 0 && match_pid == 0) {
        return base;
    }

    NSMutableArray<NSDictionary *> *filtered = [NSMutableArray arrayWithCapacity:base.count];
    for (NSDictionary *entry in base) {
        NSMutableDictionary *m = [entry mutableCopy];
        if (match_vid != 0) m[@kIOHIDVendorIDKey] = @(match_vid);
        if (match_pid != 0) m[@kIOHIDProductIDKey] = @(match_pid);
        [filtered addObject:m];
    }
    return filtered;
}

int ucon_macos_hid_enumerate(UconMacosHidInfo *out_list, size_t max_count) {
    if (!out_list || max_count == 0) return 0;

    @autoreleasepool {
        IOHIDManagerRef mgr = IOHIDManagerCreate(kCFAllocatorDefault, kIOHIDOptionsTypeNone);
        if (!mgr) return 0;
        NSArray<NSDictionary *> *matching = build_gamepad_matching_array(0, 0, 0);
        IOHIDManagerSetDeviceMatchingMultiple(mgr, (__bridge CFArrayRef)matching);
        IOReturn ret = IOHIDManagerOpen(mgr, kIOHIDOptionsTypeNone);
        if (ret != kIOReturnSuccess) {
            CFRelease(mgr);
            return 0;
        }

        CFSetRef set = IOHIDManagerCopyDevices(mgr);
        size_t written = 0;
        if (set) {
            CFIndex count = CFSetGetCount(set);
            if (count > 0) {
                IOHIDDeviceRef *devs = (IOHIDDeviceRef *)calloc((size_t)count, sizeof(IOHIDDeviceRef));
                if (devs) {
                    CFSetGetValues(set, (const void **)devs);
                    for (CFIndex i = 0; i < count && written < max_count; i++) {
                        UconMacosHidInfo info;
                        fill_hid_info(devs[i], &info);

                        bool is_gamepad = (info.primary_usage_page == 0x0001
                                           && (info.primary_usage == 0x0004
                                               || info.primary_usage == 0x0005
                                               || info.primary_usage == 0x0008));
                        bool is_known_vid = (info.vid == 0x3537 || info.vid == 0x2DC8);
                        if (info.has_vendor_fff0 || is_known_vid || is_gamepad) {
                            out_list[written++] = info;
                        }
                    }
                    free(devs);
                }
            }
            CFRelease(set);
        }

        IOHIDManagerClose(mgr, kIOHIDOptionsTypeNone);
        CFRelease(mgr);
        return (int)written;
    }
}

static bool report_passes_filter(const UconMacosHidHandle *h, uint8_t rid) {
    if (h->filter_count == 0) return true;
    for (size_t i = 0; i < h->filter_count; i++) {
        if (h->filter_ids[i] == rid) return true;
    }
    return false;
}

static void on_input_report(
    void *context,
    IOReturn result,
    void *sender,
    IOHIDReportType type,
    uint32_t reportID,
    uint8_t *report,
    CFIndex reportLength
) {
    (void)sender;
    (void)type;
    UconMacosHidHandle *h = (UconMacosHidHandle *)context;
    if (!h || result != kIOReturnSuccess || !report || reportLength <= 0) return;

    uint8_t rid = (reportID != 0) ? (uint8_t)(reportID & 0xFF) : report[0];
    if (!report_passes_filter(h, rid)) return;

    pthread_mutex_lock(&h->lock);
    if (!h->closing) {
        HidPacketSlot *slot = &h->ring[h->tail];
        size_t copy_len = (size_t)reportLength;
        bool need_prefix = (reportID != 0 && report[0] != rid);
        if (need_prefix) {
            if (copy_len > HID_MAX_REPORT_BYTES - 1) copy_len = HID_MAX_REPORT_BYTES - 1;
            slot->data[0] = rid;
            memcpy(slot->data + 1, report, copy_len);
            slot->len = (uint16_t)(copy_len + 1);
        } else {
            if (copy_len > HID_MAX_REPORT_BYTES) copy_len = HID_MAX_REPORT_BYTES;
            memcpy(slot->data, report, copy_len);
            slot->len = (uint16_t)copy_len;
        }

        h->tail = (h->tail + 1) % HID_RING_CAP;
        if (h->count == HID_RING_CAP) {
            h->head = (h->head + 1) % HID_RING_CAP;
        } else {
            h->count++;
        }
        pthread_cond_signal(&h->cond);
    }
    pthread_mutex_unlock(&h->lock);
}

static uint8_t normalize_elem_to_u8(IOHIDElementRef elem, CFIndex raw) {
    CFIndex lo = IOHIDElementGetLogicalMin(elem);
    CFIndex hi = IOHIDElementGetLogicalMax(elem);
    if (hi <= lo) return 128;
    double t = (double)(raw - lo) / (double)(hi - lo);
    if (t < 0.0) t = 0.0;
    if (t > 1.0) t = 1.0;
    return (uint8_t)(t * 255.0 + 0.5);
}

static void on_input_value(
    void *context,
    IOReturn result,
    void *sender,
    IOHIDValueRef value
) {
    (void)sender;
    UconMacosHidHandle *h = (UconMacosHidHandle *)context;
    if (!h || result != kIOReturnSuccess || !value) return;

    IOHIDElementRef elem = IOHIDValueGetElement(value);
    if (!elem) return;
    uint32_t page = IOHIDElementGetUsagePage(elem);
    uint32_t usage = IOHIDElementGetUsage(elem);
    CFIndex raw = IOHIDValueGetIntegerValue(value);

    pthread_mutex_lock(&h->lock);
    if (!h->closing) {
        bool updated = false;
        if (page == kHIDPage_GenericDesktop) {
            switch (usage) {
                case kHIDUsage_GD_X:
                    h->snapshot.lx = normalize_elem_to_u8(elem, raw);
                    updated = true;
                    break;
                case kHIDUsage_GD_Y:
                    h->snapshot.ly = normalize_elem_to_u8(elem, raw);
                    updated = true;
                    break;
                case kHIDUsage_GD_Z:
                    h->snapshot.rx = normalize_elem_to_u8(elem, raw);
                    updated = true;
                    break;
                case kHIDUsage_GD_Rz:
                    h->snapshot.ry = normalize_elem_to_u8(elem, raw);
                    updated = true;
                    break;
                case kHIDUsage_GD_Rx:
                    h->snapshot.lt = normalize_elem_to_u8(elem, raw);
                    updated = true;
                    break;
                case kHIDUsage_GD_Ry:
                    h->snapshot.rt = normalize_elem_to_u8(elem, raw);
                    updated = true;
                    break;
                case kHIDUsage_GD_Hatswitch: {
                    CFIndex lo = IOHIDElementGetLogicalMin(elem);
                    CFIndex hi = IOHIDElementGetLogicalMax(elem);
                    CFIndex rel = raw - lo;
                    CFIndex span = hi - lo;
                    if (rel < 0 || rel > span) {
                        h->snapshot.hat = 8;
                    } else if (span == 3) {
                        h->snapshot.hat = (uint8_t)(rel * 2);
                    } else if (span == 7) {
                        h->snapshot.hat = (uint8_t)rel;
                    } else {
                        h->snapshot.hat = 8;
                    }
                    updated = true;
                    break;
                }
                default:
                    break;
            }
        } else if (page == kHIDPage_Simulation) {
            if (usage == kHIDUsage_Sim_Brake) {
                h->snapshot.lt = normalize_elem_to_u8(elem, raw);
                updated = true;
            } else if (usage == kHIDUsage_Sim_Accelerator) {
                h->snapshot.rt = normalize_elem_to_u8(elem, raw);
                updated = true;
            }
        } else if (page == kHIDPage_Button && usage >= 1 && usage <= 32) {
            uint32_t mask = (1u << (usage - 1));
            if (raw != 0) {
                h->snapshot.buttons |= mask;
            } else {
                h->snapshot.buttons &= ~mask;
            }
            updated = true;
        }
        if (updated) {
            h->snapshot.seq++;
        }
    }
    pthread_mutex_unlock(&h->lock);
}

static void on_device_removed(void *context, IOReturn result, void *sender) {
    (void)result;
    (void)sender;
    UconMacosHidHandle *h = (UconMacosHidHandle *)context;
    if (!h) return;
    pthread_mutex_lock(&h->lock);
    h->disconnected = true;
    h->snapshot.disconnected = 1;
    CFRunLoopRef rl = h->run_loop ? (CFRunLoopRef)CFRetain(h->run_loop) : NULL;
    pthread_cond_broadcast(&h->cond);
    pthread_mutex_unlock(&h->lock);
    if (rl) {
        CFRunLoopStop(rl);
        CFRelease(rl);
    }
}

static void *hid_runloop_thread(void *arg) {
    UconMacosHidHandle *h = (UconMacosHidHandle *)arg;
    CFRunLoopRef rl = CFRunLoopGetCurrent();
    CFRetain(rl);

    if (h->element_mode) {
        IOHIDDeviceRegisterInputValueCallback(h->dev, on_input_value, h);
    } else {
        IOHIDDeviceRegisterInputReportCallback(
            h->dev, h->in_buf, sizeof(h->in_buf), on_input_report, h);
    }
    IOHIDDeviceRegisterRemovalCallback(h->dev, on_device_removed, h);
    IOHIDDeviceScheduleWithRunLoop(h->dev, rl, kCFRunLoopDefaultMode);

    pthread_mutex_lock(&h->lock);
    h->run_loop = rl;
    h->ready = true;
    pthread_cond_broadcast(&h->cond);
    pthread_mutex_unlock(&h->lock);

    while (true) {
        pthread_mutex_lock(&h->lock);
        bool done = h->closing || h->disconnected;
        pthread_mutex_unlock(&h->lock);
        if (done) break;
        CFRunLoopRunInMode(kCFRunLoopDefaultMode, 0.25, false);
    }

    if (h->element_mode) {
        IOHIDDeviceRegisterInputValueCallback(h->dev, NULL, NULL);
    } else {
        IOHIDDeviceRegisterInputReportCallback(h->dev, h->in_buf, sizeof(h->in_buf), NULL, NULL);
    }
    IOHIDDeviceRegisterRemovalCallback(h->dev, NULL, NULL);
    IOHIDDeviceUnscheduleFromRunLoop(h->dev, rl, kCFRunLoopDefaultMode);

    pthread_mutex_lock(&h->lock);
    CFRunLoopRef to_release = h->run_loop;
    h->run_loop = NULL;
    pthread_mutex_unlock(&h->lock);
    if (to_release) {
        CFRelease(to_release);
    }
    return NULL;
}

static int open_hid_internal(
    uint16_t target_usage_page,
    uint16_t match_vid,
    uint16_t match_pid,
    uint64_t match_registry_id,
    bool element_mode,
    const uint8_t *filter_ids,
    size_t filter_count,
    void **out_handle,
    UconMacosHidInfo *out_info,
    char *err_buf,
    size_t err_cap
) {
    if (!out_handle) return UCON_HID_ERR;
    *out_handle = NULL;

    @autoreleasepool {
        IOHIDManagerRef mgr = IOHIDManagerCreate(kCFAllocatorDefault, kIOHIDOptionsTypeNone);
        if (!mgr) {
            set_err(err_buf, err_cap, "IOHIDManagerCreate failed");
            return UCON_HID_ERR;
        }
        NSArray<NSDictionary *> *matching = build_gamepad_matching_array(
            target_usage_page, match_vid, match_pid);
        IOHIDManagerSetDeviceMatchingMultiple(mgr, (__bridge CFArrayRef)matching);
        IOReturn ret = IOHIDManagerOpen(mgr, kIOHIDOptionsTypeNone);
        if (ret != kIOReturnSuccess) {
            CFRelease(mgr);
            set_err(err_buf, err_cap, "IOHIDManagerOpen failed (0x%08x)", (uint32_t)ret);
            return UCON_HID_ERR;
        }

        IOHIDDeviceRef chosen = NULL;
        UconMacosHidInfo chosen_info;
        memset(&chosen_info, 0, sizeof(chosen_info));

        CFSetRef set = IOHIDManagerCopyDevices(mgr);
        if (set) {
            CFIndex count = CFSetGetCount(set);
            if (count > 0) {
                IOHIDDeviceRef *devs = (IOHIDDeviceRef *)calloc((size_t)count, sizeof(IOHIDDeviceRef));
                if (devs) {
                    CFSetGetValues(set, (const void **)devs);
                    for (CFIndex i = 0; i < count; i++) {
                        UconMacosHidInfo info;
                        fill_hid_info(devs[i], &info);

                        if (match_registry_id != 0 && info.registry_id != match_registry_id) continue;
                        if (target_usage_page != 0 && !hid_device_has_usage_page(devs[i], target_usage_page)) {
                            continue;
                        }
                        if (match_vid != 0 && info.vid != match_vid) continue;
                        if (match_pid != 0 && info.pid != match_pid) continue;

                        if (!chosen || (target_usage_page != 0
                                        && info.primary_usage_page == target_usage_page
                                        && chosen_info.primary_usage_page != target_usage_page)) {
                            if (chosen) CFRelease(chosen);
                            chosen = (IOHIDDeviceRef)CFRetain(devs[i]);
                            chosen_info = info;
                        }
                    }
                    free(devs);
                }
            }
            CFRelease(set);
        }

        if (!chosen) {
            IOHIDManagerClose(mgr, kIOHIDOptionsTypeNone);
            CFRelease(mgr);
            set_err(err_buf, err_cap, "no matching IOHIDDevice found");
            return UCON_HID_NOT_FOUND;
        }

        ret = IOHIDDeviceOpen(chosen, kIOHIDOptionsTypeNone);
        if (ret != kIOReturnSuccess) {
            CFRelease(chosen);
            IOHIDManagerClose(mgr, kIOHIDOptionsTypeNone);
            CFRelease(mgr);
            set_err(err_buf, err_cap, "IOHIDDeviceOpen(%04x:%04x) failed (0x%08x)",
                    chosen_info.vid, chosen_info.pid, (uint32_t)ret);
            return UCON_HID_ERR;
        }

        UconMacosHidHandle *h = (UconMacosHidHandle *)calloc(1, sizeof(UconMacosHidHandle));
        if (!h) {
            IOHIDDeviceClose(chosen, kIOHIDOptionsTypeNone);
            CFRelease(chosen);
            IOHIDManagerClose(mgr, kIOHIDOptionsTypeNone);
            CFRelease(mgr);
            set_err(err_buf, err_cap, "out of memory");
            return UCON_HID_ERR;
        }

        h->mgr = mgr;
        h->dev = chosen;
        h->info = chosen_info;
        h->element_mode = element_mode;
        h->snapshot.lx = 128;
        h->snapshot.ly = 128;
        h->snapshot.rx = 128;
        h->snapshot.ry = 128;
        h->snapshot.hat = 8;

        if (filter_ids && filter_count > 0) {
            if (filter_count > sizeof(h->filter_ids)) filter_count = sizeof(h->filter_ids);
            memcpy(h->filter_ids, filter_ids, filter_count);
            h->filter_count = filter_count;
        }

        pthread_mutex_init(&h->lock, NULL);
        pthread_cond_init(&h->cond, NULL);

        if (pthread_create(&h->thread, NULL, hid_runloop_thread, h) != 0) {
            pthread_cond_destroy(&h->cond);
            pthread_mutex_destroy(&h->lock);
            IOHIDDeviceClose(chosen, kIOHIDOptionsTypeNone);
            CFRelease(chosen);
            IOHIDManagerClose(mgr, kIOHIDOptionsTypeNone);
            CFRelease(mgr);
            free(h);
            set_err(err_buf, err_cap, "failed to spawn IOHID runloop thread");
            return UCON_HID_ERR;
        }
        h->thread_started = true;

        pthread_mutex_lock(&h->lock);
        while (!h->ready) {
            pthread_cond_wait(&h->cond, &h->lock);
        }
        pthread_mutex_unlock(&h->lock);

        if (out_info) *out_info = chosen_info;
        *out_handle = h;
        return UCON_HID_OK;
    }
}

int ucon_macos_hid_open(
    uint16_t target_usage_page,
    uint16_t match_vid,
    uint16_t match_pid,
    uint64_t match_registry_id,
    const uint8_t *filter_ids,
    size_t filter_count,
    void **out_handle,
    UconMacosHidInfo *out_info,
    char *err_buf,
    size_t err_cap
) {
    return open_hid_internal(
        target_usage_page, match_vid, match_pid, match_registry_id,
        false, filter_ids, filter_count, out_handle, out_info, err_buf, err_cap
    );
}

int ucon_macos_hid_open_elements(
    uint16_t match_vid,
    uint16_t match_pid,
    uint64_t match_registry_id,
    void **out_handle,
    UconMacosHidInfo *out_info,
    char *err_buf,
    size_t err_cap
) {
    return open_hid_internal(
        0, match_vid, match_pid, match_registry_id,
        true, NULL, 0, out_handle, out_info, err_buf, err_cap
    );
}

void ucon_macos_hid_snapshot(void *handle, UconMacosGamepadSnapshot *out_snap) {
    UconMacosHidHandle *h = (UconMacosHidHandle *)handle;
    if (!h || !out_snap) return;
    pthread_mutex_lock(&h->lock);
    *out_snap = h->snapshot;
    pthread_mutex_unlock(&h->lock);
}

int ucon_macos_hid_write(
    void *handle,
    const uint8_t *data,
    size_t len,
    char *err_buf,
    size_t err_cap
) {
    UconMacosHidHandle *h = (UconMacosHidHandle *)handle;
    if (!h || !data || len == 0) {
        set_err(err_buf, err_cap, "invalid IOHID write arguments");
        return UCON_HID_ERR;
    }

    pthread_mutex_lock(&h->lock);
    bool gone = h->disconnected || h->closing;
    pthread_mutex_unlock(&h->lock);
    if (gone) {
        set_err(err_buf, err_cap, "HID device disconnected");
        return UCON_HID_DISCONNECT;
    }

    CFIndex report_id = (CFIndex)data[0];
    IOReturn ret = IOHIDDeviceSetReport(
        h->dev,
        kIOHIDReportTypeOutput,
        report_id,
        data,
        (CFIndex)len
    );
    if (ret != kIOReturnSuccess) {
        if (ret == kIOReturnNoDevice || ret == kIOReturnNotAttached || ret == kIOReturnOffline) {
            pthread_mutex_lock(&h->lock);
            h->disconnected = true;
            pthread_cond_broadcast(&h->cond);
            pthread_mutex_unlock(&h->lock);
            set_err(err_buf, err_cap, "HID device disconnected (0x%08x)", (uint32_t)ret);
            return UCON_HID_DISCONNECT;
        }
        set_err(err_buf, err_cap, "IOHIDDeviceSetReport(id=0x%02x, len=%zu) failed (0x%08x)",
                (unsigned)report_id, len, (uint32_t)ret);
        return UCON_HID_ERR;
    }
    return (int)len;
}

int ucon_macos_hid_read_timeout(
    void *handle,
    uint8_t *out_data,
    size_t max_len,
    uint32_t timeout_ms,
    char *err_buf,
    size_t err_cap
) {
    UconMacosHidHandle *h = (UconMacosHidHandle *)handle;
    if (!h || !out_data || max_len == 0) {
        set_err(err_buf, err_cap, "invalid IOHID read arguments");
        return UCON_HID_ERR;
    }

    struct timespec ts;
    clock_gettime(CLOCK_REALTIME, &ts);
    uint64_t add_ns = (uint64_t)timeout_ms * 1000000ULL;
    ts.tv_sec += (time_t)(add_ns / 1000000000ULL);
    ts.tv_nsec += (long)(add_ns % 1000000000ULL);
    if (ts.tv_nsec >= 1000000000L) {
        ts.tv_sec += 1;
        ts.tv_nsec -= 1000000000L;
    }

    pthread_mutex_lock(&h->lock);
    while (h->count == 0 && !h->disconnected && !h->closing) {
        int rc = pthread_cond_timedwait(&h->cond, &h->lock, &ts);
        if (rc == ETIMEDOUT) {
            pthread_mutex_unlock(&h->lock);
            return UCON_HID_TIMEOUT;
        }
    }

    if (h->count == 0) {
        pthread_mutex_unlock(&h->lock);
        set_err(err_buf, err_cap, "HID device disconnected");
        return UCON_HID_DISCONNECT;
    }

    HidPacketSlot *slot = &h->ring[h->head];
    size_t n = slot->len;
    if (n > max_len) n = max_len;
    memcpy(out_data, slot->data, n);
    h->head = (h->head + 1) % HID_RING_CAP;
    h->count--;
    pthread_mutex_unlock(&h->lock);
    return (int)n;
}

void ucon_macos_hid_close(void *handle) {
    UconMacosHidHandle *h = (UconMacosHidHandle *)handle;
    if (!h) return;

    pthread_mutex_lock(&h->lock);
    h->closing = true;
    CFRunLoopRef rl = h->run_loop ? (CFRunLoopRef)CFRetain(h->run_loop) : NULL;
    pthread_cond_broadcast(&h->cond);
    pthread_mutex_unlock(&h->lock);

    if (rl) {
        CFRunLoopStop(rl);
        CFRelease(rl);
    }
    if (h->thread_started) {
        pthread_join(h->thread, NULL);
    }

    if (h->dev) {
        IOHIDDeviceClose(h->dev, kIOHIDOptionsTypeNone);
        CFRelease(h->dev);
    }
    if (h->mgr) {
        IOHIDManagerClose(h->mgr, kIOHIDOptionsTypeNone);
        CFRelease(h->mgr);
    }
    pthread_cond_destroy(&h->cond);
    pthread_mutex_destroy(&h->lock);
    free(h);
}
