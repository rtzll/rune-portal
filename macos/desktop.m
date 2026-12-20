#import <AppKit/AppKit.h>
#import <ApplicationServices/ApplicationServices.h>
#import <ScreenCaptureKit/ScreenCaptureKit.h>
#include <unistd.h>

// All coordinates are Quartz points, with (0,0) at the primary display's upper left.
typedef struct { float x,y,w,h; } RPRect;
typedef struct { RPRect frame; uint32_t id; int32_t pid; } Window;
typedef struct { float x,y; bool down; } Mouse;
static RPRect rect(CGRect r) {
    return (RPRect){r.origin.x,r.origin.y,r.size.width,r.size.height};
}

RPRect rp_work_area(void) {
    NSScreen *screen = NSScreen.screens.firstObject;
    CGRect area = screen.visibleFrame;
    area.origin.y = screen.frame.size.height - CGRectGetMaxY(area);
    return rect(area);
}

typedef struct { RPRect frame,work; uint32_t id; } RPScreen;
size_t rp_screens(RPScreen *out,size_t limit) {
    CGFloat top=NSScreen.screens.firstObject.frame.size.height;
    size_t i=0;
    for (NSScreen *s in NSScreen.screens) {
        if (i>=limit) break;
        NSRect f=s.frame, w=s.visibleFrame;
        f.origin.y=top-NSMaxY(f);
        w.origin.y=top-NSMaxY(w);
        out[i++]=(RPScreen){rect(f),rect(w),[s.deviceDescription[@"NSScreenNumber"] unsignedIntValue]};
    }
    return i;
}

Mouse rp_mouse(void) {
    NSPoint p = NSEvent.mouseLocation;
    return (Mouse){p.x, NSScreen.screens.firstObject.frame.size.height-p.y,
                   (NSEvent.pressedMouseButtons & 1) != 0};
}

bool rp_sound_enabled(void) {
    return [NSUserDefaults.standardUserDefaults boolForKey:@"PortalSound"];
}
bool rp_continuous(void) {
    return ![NSUserDefaults.standardUserDefaults boolForKey:@"ReleaseOnly"];
}
bool rp_warp(int32_t pid, float x, float y) {
    if (NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier != pid ||
        !(NSEvent.pressedMouseButtons & 1)) return false;
    return CGWarpMouseCursorPosition(CGPointMake(x,y)) == kCGErrorSuccess;
}

bool rp_access(bool prompt) {
    if (!prompt) return AXIsProcessTrusted();
    NSDictionary *options = @{(__bridge NSString *)kAXTrustedCheckOptionPrompt:@YES};
    return AXIsProcessTrustedWithOptions((__bridge CFDictionaryRef)options);
}
bool rp_capture_access(bool prompt) {
    return CGPreflightScreenCaptureAccess() || (prompt && CGRequestScreenCaptureAccess());
}

// Identify a normal, on-screen window without reading titles or requesting screen capture.
static Window findWindow(uint32_t wanted, Mouse mouse, bool finder) {
    @autoreleasepool {
        CGWindowListOption options = wanted ? kCGWindowListOptionIncludingWindow :
            kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements;
        NSArray *windows = CFBridgingRelease(CGWindowListCopyWindowInfo(options,wanted));
        for (NSDictionary *info in windows) {
            int pid = [info[(id)kCGWindowOwnerPID] intValue];
            if (pid == getpid() || [info[(id)kCGWindowLayer] intValue] != 0 ||
                ![info[(id)kCGWindowIsOnscreen] boolValue] || [info[(id)kCGWindowAlpha] floatValue] == 0) continue;
            CGRect frame;
            if (!CGRectMakeWithDictionaryRepresentation((__bridge CFDictionaryRef)info[(id)kCGWindowBounds],&frame)) continue;
            if (finder) {
                NSRunningApplication *app = NSWorkspace.sharedWorkspace.frontmostApplication;
                if (pid != app.processIdentifier || ![app.bundleIdentifier isEqualToString:@"com.apple.finder"]
                    || frame.size.width < 250 || frame.size.height < 130
                    || !CGRectContainsPoint(CGDisplayBounds(CGMainDisplayID()),CGPointMake(CGRectGetMidX(frame),CGRectGetMidY(frame)))) continue;
            } else if (!wanted && !CGRectContainsPoint(frame,CGPointMake(mouse.x,mouse.y))) continue;
            if (frame.size.width < 100 || frame.size.height < 50) break;
            return (Window){rect(frame),[info[(id)kCGWindowNumber] unsignedIntValue],pid};
        }
        return (Window){0};
    }
}

Window rp_window(uint32_t wanted, Mouse mouse) { return findWindow(wanted,mouse,false); }
Window rp_finder(void) { return findWindow(0,(Mouse){0},true); }

static id attribute(AXUIElementRef ref, CFStringRef key) {
    CFTypeRef value = NULL;
    AXUIElementCopyAttributeValue(ref,key,&value);
    return CFBridgingRelease(value);
}

// Match the released window again, after the Window Server has finished the drag.
// A stale or ambiguous match must never redirect a different window of the same app.
bool rp_land(Window w, float x, float y, bool probe) {
    if (!rp_access(false) || NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier != w.pid)
        return false;
    Window live = rp_window(w.id,(Mouse){0});
    if (live.pid != w.pid || fabs(live.frame.x-w.frame.x)>4 || fabs(live.frame.y-w.frame.y)>4) return false;
    AXUIElementRef app = AXUIElementCreateApplication(w.pid);
    AXUIElementSetMessagingTimeout(app,0.15);
    NSArray *windows = attribute(app,kAXWindowsAttribute);
    CFRelease(app);
    __attribute__((objc_precise_lifetime)) id matchedWindow = nil;
    for (id item in windows) {
        AXUIElementRef win = (__bridge AXUIElementRef)item;
        AXUIElementSetMessagingTimeout(win,0.15);
        id p = attribute(win,kAXPositionAttribute), s = attribute(win,kAXSizeAttribute);
        CGPoint origin;
        CGSize size;
        if (!p || !s || !AXValueGetValue((__bridge AXValueRef)p,kAXValueCGPointType,&origin)
            || !AXValueGetValue((__bridge AXValueRef)s,kAXValueCGSizeType,&size)) continue;
        if (fabs(origin.x-w.frame.x)>4 || fabs(origin.y-w.frame.y)>4 ||
            fabs(size.width-w.frame.w)>4 || fabs(size.height-w.frame.h)>4) continue;
        if (matchedWindow) return false;
        matchedWindow = item;
    }
    AXUIElementRef match = (__bridge AXUIElementRef)matchedWindow;
    Boolean writable = false;
    if (!match || [attribute(match,CFSTR("AXFullScreen")) boolValue] ||
        AXUIElementIsAttributeSettable(match,kAXPositionAttribute,&writable) != kAXErrorSuccess || !writable)
        return false;
    if (probe) return true;
    CGPoint point = CGPointMake(x,y);
    AXValueRef value = AXValueCreate(kAXValueCGPointType,&point);
    AXError result = AXUIElementSetAttributeValue(match,kAXPositionAttribute,value);
    CFRelease(value);
    return result == kAXErrorSuccess;
}

// A capture belongs to exactly one drag. Convert pixels off the main thread,
// then publish them to the matching Rust buffer. Never capture audio or save files.
extern void rp_pixels(uint64_t token, uint32_t slot, const uint8_t *bytes, uint32_t w, uint32_t h);
extern void rp_failed(uint64_t token);
static uint64_t generation;
static void snapshot(SCContentFilter *filter, CGSize size, int slot, uint64_t token) {
    if (size.width < 1 || size.height < 1) { rp_failed(token); return; }
    SCStreamConfiguration *config = [SCStreamConfiguration new];
    config.showsCursor = NO;
    config.ignoreShadowsSingleWindow = YES;
    config.scalesToFit = YES;
    config.capturesAudio = NO;
    CGFloat scale = MIN(MAX(1,filter.pointPixelScale), (slot ? 3200.0 : 4096.0)/MAX(size.width,size.height));
    config.width = MAX(1,round(size.width*scale));
    config.height = MAX(1,round(size.height*scale));
    [SCScreenshotManager captureImageWithFilter:filter configuration:config
        completionHandler:^(CGImageRef image, NSError *error) {
        if (error || !image) {
            NSLog(@"Rune Portal: image %d unavailable %@ (%ld)",slot,error.domain,(long)error.code);
            rp_failed(token); return;
        }
        CGImageRetain(image);
        dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED,0), ^{
            size_t width = CGImageGetWidth(image), height = CGImageGetHeight(image);
            CGColorSpaceRef space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
            CGContextRef context = CGBitmapContextCreate(NULL,width,height,8,width*4,
                space,kCGBitmapByteOrder32Big | kCGImageAlphaPremultipliedLast);
            CGColorSpaceRelease(space);
            if (context) {
                CGContextDrawImage(context,CGRectMake(0,0,width,height),image);
                rp_pixels(token,slot,CGBitmapContextGetData(context),(uint32_t)width,(uint32_t)height);
                CGContextRelease(context);
            } else { rp_failed(token); }
            CGImageRelease(image);
        });
    }];
}

extern void rp_start_live(SCContentFilter *, CGSize, uint64_t);
extern void rp_stop_live(void);
void rp_clear(uint64_t token) { generation = token; rp_stop_live(); }
void rp_capture(uint32_t windowID, uint64_t token, const uint32_t *ids, size_t count) {
    NSData *displays=[NSData dataWithBytes:ids length:count*sizeof(uint32_t)];
    rp_clear(token);
    // Normal drags are gated by preflight in World::track. The explicit
    // Finder test lets ScreenCaptureKit perform its own permission check.
    [SCShareableContent getShareableContentExcludingDesktopWindows:NO onScreenWindowsOnly:YES
        completionHandler:^(SCShareableContent *content, NSError *error) {
        if (error) {
            NSLog(@"Rune Portal: ScreenCaptureKit shareable content error %@ (%ld)",error.domain,(long)error.code);
            rp_failed(token); return;
        }
        dispatch_async(dispatch_get_main_queue(), ^{
            if (token != generation) return;
            SCWindow *source = nil;

            NSMutableArray *omit = [NSMutableArray array];

            for (SCWindow *w in content.windows) {
                if (w.windowID == windowID) source = w;
                if (w.windowID == windowID || w.owningApplication.processID == getpid()) [omit addObject:w];
            }
            if (!source) {
                rp_failed(token); return;
            }
            SCContentFilter *window = [[SCContentFilter alloc] initWithDesktopIndependentWindow:source];
            snapshot(window,source.frame.size,0,token);
            rp_start_live(window,source.frame.size,token);
            const uint32_t *wanted=displays.bytes;
            for (size_t i=0;i<count;i++) {
                if (!wanted[i]) continue;
                SCDisplay *display=nil;
                for (SCDisplay *d in content.displays) if (d.displayID==wanted[i]) display=d;
                if (!display) {rp_failed(token);return;}
                snapshot([[SCContentFilter alloc] initWithDisplay:display excludingWindows:omit],display.frame.size,(int)i+1,token);
            }
        });
    }];
}

// Both mouse buttons open the native menu. Query the two permissions only
// when the menu opens, so returning from Settings refreshes its checkmarks.
extern void rp_command(int32_t command);
@interface RPMenu : NSObject <NSMenuDelegate>
@property(nonatomic,strong) NSStatusItem *item;
@end

@implementation RPMenu
- (void)performCommand:(NSMenuItem *)item {
    if (item.tag==13) {
        [NSUserDefaults.standardUserDefaults setBool:!rp_sound_enabled() forKey:@"PortalSound"];
        return;
    }
    if (item.tag==11) [NSUserDefaults.standardUserDefaults setBool:rp_continuous() forKey:@"ReleaseOnly"];
    rp_command((int32_t)item.tag);
}
- (void)menuNeedsUpdate:(NSMenu *)menu {
    [menu itemWithTag:13].state = rp_sound_enabled();
    [menu itemWithTag:11].state = rp_continuous();
    [menu itemWithTag:4].state = rp_access(false) ? NSControlStateValueOn : NSControlStateValueOff;
    BOOL ready = rp_capture_access(false);
    [menu itemWithTag:5].title = ready ? @"Split Preview · Screen Recording Settings…" : @"Enable Split Preview…";
    [menu itemWithTag:5].state = ready ? NSControlStateValueOn : NSControlStateValueOff;
    [menu itemWithTag:4].title = rp_access(false) ? @"Window Control · Accessibility Settings…" : @"Enable Window Control…";
}
- (void)add:(NSInteger)tag title:(NSString *)title {
    NSMenuItem *entry = [self.item.menu addItemWithTitle:title action:@selector(performCommand:) keyEquivalent:@""];
    entry.tag = tag;
    entry.target = self;
}
@end

static RPMenu *controller;
void rp_menu(bool shortcut) {
    controller = [RPMenu new];
    NSStatusItem *item = [NSStatusBar.systemStatusBar statusItemWithLength:NSVariableStatusItemLength];
    controller.item = item;
    NSImage *icon = [NSImage imageWithSize:NSMakeSize(22,18) flipped:NO drawingHandler:^BOOL(NSRect __unused r) {
        [NSColor.blackColor setStroke];
        for (int i=0;i<2;++i) {
            NSBezierPath *path = [NSBezierPath bezierPathWithOvalInRect:NSMakeRect(3+i*10,1.5,6,15)];
            path.lineWidth = 1.65;
            [path stroke];
        }
        return YES;
    }];
    icon.template = YES;
    item.button.image = icon;
    item.button.toolTip = @"Rune Portal";
    NSMenu *menu = [[NSMenu alloc] initWithTitle:@"Rune Portal"];
    item.menu = menu;
    [controller add:14 title:@"Set Up Rune Portal…"];
    [controller add:5 title:@"Enable Split Preview…"];
    [controller add:4 title:@"Enable Window Control…"];
    [menu addItem:NSMenuItem.separatorItem];
    [controller add:1 title:shortcut ? @"Place Portals      ⌃⇧P" : @"Place Portals"];
    [controller add:2 title:@"Use Real Windows"];
    [controller add:12 title:@"Span Two Displays"];
    [controller add:11 title:@"Continuous Traversal"];
    [controller add:13 title:@"Portal Sounds"];
    [controller add:10 title:@"Try Finder Split"];
    [controller add:3 title:@"Practice Window"];
    [menu addItem:NSMenuItem.separatorItem];

    [controller add:9 title:@"Show Rune Portal in Finder"];
    [menu addItem:NSMenuItem.separatorItem];
    [controller add:6 title:@"Reset Portals"];
    [controller add:7 title:@"Hide or Show Portals"];
    [menu addItem:NSMenuItem.separatorItem];
    [controller add:8 title:@"Quit Rune Portal"];
    menu.delegate = controller;
    if ([NSBundle.mainBundle.bundleIdentifier isEqualToString:@"local.rune-portal.app"] &&
        NSProcessInfo.processInfo.arguments.count==1 && ![NSUserDefaults.standardUserDefaults boolForKey:@"DidShowSetup"]) {
        [NSUserDefaults.standardUserDefaults setBool:YES forKey:@"DidShowSetup"];
        if (!rp_access(false) || !rp_capture_access(false)) rp_command(14);
    }
}

void rp_mode(bool practice) {
    NSMenu *menu = controller.item.menu;
    [menu itemWithTag:2].state = practice ? NSControlStateValueOff : NSControlStateValueOn;
    [menu itemWithTag:3].state = practice ? NSControlStateValueOn : NSControlStateValueOff;
}

#ifdef RP_CHECK
bool rp_test_menu(void) {
    NSMenu *menu = controller.item.menu;
    if (!menu || ![menu itemWithTag:14] || ![menu itemWithTag:4] || ![menu itemWithTag:5]) return false;
    [menu performActionForItemAtIndex:[menu indexOfItemWithTag:1]];
    return true;
}
#endif

void rp_settings(bool capture) {
    // Explicit menu selections register the app with TCC if needed.
    if (capture) rp_capture_access(true);
    else if (@available(macOS 27.3, *)) {
        NSDictionary *options = @{(__bridge NSString *)kAXTrustedCheckOptionPrompt:@YES,
            (__bridge NSString *)kAXTrustedCheckOptionTargetBundleIdentifier:@"com.apple.finder"};
        AXIsProcessTrustedWithOptions((__bridge CFDictionaryRef)options);
    } else rp_access(true);
    NSString *pane = capture ? @"Privacy_ScreenCapture" : @"Privacy_Accessibility";
    NSString *link = [@"x-apple.systempreferences:com.apple.preference.security?" stringByAppendingString:pane];
    [NSWorkspace.sharedWorkspace openURL:[NSURL URLWithString:link]];
}
void rp_reveal(void) {
    [NSWorkspace.sharedWorkspace activateFileViewerSelectingURLs:@[NSBundle.mainBundle.bundleURL]];
}

void rp_play(const uint8_t *bytes, size_t length) {
    static NSSound *voices[3];
    static unsigned voice;
    NSData *data=[NSData dataWithBytes:bytes length:length];
    NSSound *sound=[[NSSound alloc] initWithData:data];
    if (!sound) return;
    [voices[voice] stop];
    voices[voice]=sound;
    voice=(voice+1)%3;
    [sound play];
}
