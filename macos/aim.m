#import <AppKit/AppKit.h>

// A temporary key panel owns the cursor and the two buttons. No global
// mouse monitor or cursor hiding, and no input interception after dismissal.
@interface RPAimPanel : NSPanel
@end
@interface RPAimView : NSView
@property(nonatomic, strong) NSCursor *reticle;
@end

typedef struct { float x, y; uint32_t buttons; } Aim;
static RPAimPanel *panel;
static NSMutableArray<RPAimPanel *> *surfaces;
static NSRunningApplication *previous;
static Aim shots[2];
static uint32_t pending;
static bool done;
static uint32_t placed;
static NSCursor *cursors[3];

// A centered, high-contrast sight. The two sides map to the mouse buttons.
// The pips fill independently, so the placement order is visible at a glance.
static NSImage *reticleImage(uint32_t state) {
    return [NSImage imageWithSize:NSMakeSize(52,52) flipped:NO drawingHandler:^BOOL(NSRect __unused bounds) {
        NSColor *ink=[NSColor colorWithSRGBRed:0.025 green:0.055 blue:0.12 alpha:0.93];
        for (int i=0;i<2;++i) {
            [NSGraphicsContext saveGraphicsState];
            NSAffineTransform *transform=[NSAffineTransform transform];
            [transform translateXBy:26 yBy:26];
            [transform scaleXBy:i?1:-1 yBy:1];
            [transform concat];
            BOOL set=(state & (1u<<i))!=0;
            NSColor *tint=i ? [NSColor colorWithSRGBRed:1 green:0.52 blue:0.095 alpha:1]
                            : [NSColor colorWithSRGBRed:0.08 green:0.73 blue:1 alpha:1];
            NSBezierPath *arc=[NSBezierPath bezierPath];
            [arc moveToPoint:NSMakePoint(7,17)];
            [arc curveToPoint:NSMakePoint(7,-17)
                controlPoint1:NSMakePoint(24,11.5) controlPoint2:NSMakePoint(24,-11.5)];
            [arc curveToPoint:NSMakePoint(7,17)
                controlPoint1:NSMakePoint(17,-8.5) controlPoint2:NSMakePoint(17,8.5)];
            [arc closePath];
            arc.lineJoinStyle=NSLineJoinStyleRound;
            arc.lineWidth=2.5;
            NSShadow *halo=[NSShadow new];
            halo.shadowColor=[tint colorWithAlphaComponent:0.85];
            halo.shadowBlurRadius=4;
            halo.shadowOffset=NSZeroSize;
            [halo set];
            [ink setStroke]; [arc stroke];
            [tint setFill]; [arc fill];
            NSBezierPath *pip=[NSBezierPath bezierPathWithOvalInRect:NSMakeRect(6.6,-2.1,4.2,4.2)];
            [ink setFill]; [pip fill];
            pip.lineWidth=1.4;
            [tint setStroke]; [pip stroke];
            if (set) {
                [NSColor.whiteColor setFill]; [pip fill];
                NSBezierPath *highlight=[NSBezierPath bezierPath];
                [highlight moveToPoint:NSMakePoint(13.5,9)];
                [highlight curveToPoint:NSMakePoint(13.5,-9)
                    controlPoint1:NSMakePoint(17.5,4) controlPoint2:NSMakePoint(17.5,-4)];
                highlight.lineWidth=1.6;
                highlight.lineCapStyle=NSLineCapStyleRound;
                [NSColor.whiteColor setStroke]; [highlight stroke];
            }
            [NSGraphicsContext restoreGraphicsState];
        }
        NSBezierPath *dot=[NSBezierPath bezierPathWithOvalInRect:NSMakeRect(24.25,24.25,3.5,3.5)];
        dot.lineWidth=2.8;
        [ink setStroke]; [dot stroke];
        [NSColor.whiteColor setFill]; [dot fill];
        return YES;
    }];
}
static void setReticle(uint32_t state) {
    if (state>=3) return;
    if (!cursors[state]) cursors[state]=[[NSCursor alloc] initWithImage:reticleImage(state) hotSpot:NSMakePoint(26,26)];
    for (RPAimPanel *surface in surfaces) {
        RPAimView *view=(RPAimView *)surface.contentView;
        view.reticle=cursors[state];
        [surface invalidateCursorRectsForView:view];
    }
    [cursors[state] set];
}

@implementation RPAimPanel
- (BOOL)canBecomeKeyWindow { return YES; }
- (void)resignKeyWindow {
    [super resignKeyWindow];
    dispatch_async(dispatch_get_main_queue(), ^{
        if ([surfaces containsObject:self] && !(NSApp.keyWindow && [(NSArray *)surfaces containsObject:NSApp.keyWindow])) done=true;
    });
}
@end

@implementation RPAimView
- (BOOL)acceptsFirstResponder { return YES; }
- (BOOL)acceptsFirstMouse:(NSEvent *)event { return YES; }
- (void)resetCursorRects {
    [self addCursorRect:self.bounds cursor:self.reticle];
}
- (void)mouseMoved:(NSEvent *)event { [self.reticle set]; }
- (void)fire:(NSEvent *)event index:(NSUInteger)i {
    if (done) return;
    NSPoint p = [self.window convertPointToScreen:event.locationInWindow];
    shots[i] = (Aim){p.x, NSScreen.screens.firstObject.frame.size.height-p.y, 1u<<i};
    pending |= 1u<<i;
    placed |= 1u<<i;
    setReticle(placed);
}
- (void)mouseDown:(NSEvent *)event {
    [self fire:event index:(event.modifierFlags & NSEventModifierFlagControl) ? 1 : 0];
}
- (void)rightMouseDown:(NSEvent *)event { [self fire:event index:1]; }
- (void)keyDown:(NSEvent *)event {
    if (event.keyCode == 53) done = true;
    else [super keyDown:event];
}
- (void)cancelOperation:(id)sender { done = true; }
@end

bool rp_begin_aim(void) {
    if (panel) return true;
    placed=0;
    surfaces=[NSMutableArray array];
    for (NSScreen *screen in NSScreen.screens) {
        panel = [[RPAimPanel alloc] initWithContentRect:screen.visibleFrame
            styleMask:(NSWindowStyleMaskBorderless | NSWindowStyleMaskNonactivatingPanel) backing:NSBackingStoreBuffered defer:NO];
        panel.releasedWhenClosed = NO;
        panel.opaque = NO;
        panel.backgroundColor = [NSColor colorWithWhite:0 alpha:0.035];
        panel.hasShadow = NO;
        panel.hidesOnDeactivate = NO;
        panel.level = NSStatusWindowLevel+3;
        panel.collectionBehavior = NSWindowCollectionBehaviorMoveToActiveSpace | NSWindowCollectionBehaviorFullScreenAuxiliary;
        panel.acceptsMouseMovedEvents = YES;
        RPAimView *view = [[RPAimView alloc] initWithFrame:panel.contentView.bounds];
        view.reticle=NSCursor.arrowCursor;
        panel.contentView = view;
        [surfaces addObject:panel];
        [panel orderFrontRegardless];
        [panel resetCursorRects];
    }
    panel=surfaces.firstObject;
    pending = 0;
    done = false;
    previous = NSWorkspace.sharedWorkspace.frontmostApplication;
    [NSApp activate];
    [panel makeKeyAndOrderFront:nil];
    [panel makeFirstResponder:panel.contentView];
    [panel resetCursorRects];
    setReticle(0);
    return true;
}

Aim rp_next_shot(void) {
    if (pending) {
        NSUInteger i = (pending & 1) ? 0 : 1;
        pending &= ~(1u<<i);
        return shots[i];
    }
    return (Aim){0,0,done ? 4u : 0u};
}
void rp_end_aim(void) {
    if (!panel) return;
    for (RPAimPanel *surface in surfaces) [surface orderOut:nil];
    surfaces=nil;
    panel = nil;
    [NSCursor.arrowCursor set];
    if (NSApp.active && previous && previous.processIdentifier != NSRunningApplication.currentApplication.processIdentifier)
        [previous activateWithOptions:0];
    previous = nil;
}

#ifdef RP_CHECK
// Dispatch directly to our panel for --smoke. Nothing is posted to the system.
bool rp_test_aim(float x, float y, int button) {
    if (!panel.visible || placed>=3) return false;
    for (RPAimPanel *surface in surfaces) {
        NSCursor *cursor=((RPAimView *)surface.contentView).reticle;
        if (!cursor || cursor!=cursors[placed] || !NSEqualPoints(cursor.hotSpot,NSMakePoint(26,26))) return false;
    }
    if (!panel || !panel.isKeyWindow) return false;
    NSPoint screen = NSMakePoint(x,NSScreen.screens.firstObject.frame.size.height-y);
    NSPoint point = [panel convertPointFromScreen:screen];
    if (button==2) {
        [panel sendEvent:[NSEvent keyEventWithType:NSEventTypeKeyDown location:point modifierFlags:0
            timestamp:0 windowNumber:panel.windowNumber context:nil characters:@"\033"
            charactersIgnoringModifiers:@"\033" isARepeat:NO keyCode:53]];
    } else {
        for (int up=0;up<2;up++) {
            NSEventType type = button ? (up ? NSEventTypeRightMouseUp : NSEventTypeRightMouseDown)
                : (up ? NSEventTypeLeftMouseUp : NSEventTypeLeftMouseDown);
            [panel sendEvent:[NSEvent mouseEventWithType:type location:point modifierFlags:0
                timestamp:0 windowNumber:panel.windowNumber context:nil eventNumber:0 clickCount:1 pressure:1]];
        }
    }
    return true;
}
#endif
