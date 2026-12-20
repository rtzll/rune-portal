// Render only local artwork. No screen access, desktop icons, clock or user menu extras.
#import "../../macos/aim.m"
#import <ImageIO/ImageIO.h>

static void asset(NSString *name, int w, int h, void (^draw)(void)) {
    NSBitmapImageRep *bitmap=[[NSBitmapImageRep alloc] initWithBitmapDataPlanes:NULL
        pixelsWide:2*w pixelsHigh:2*h bitsPerSample:8 samplesPerPixel:4 hasAlpha:YES
        isPlanar:NO colorSpaceName:NSCalibratedRGBColorSpace
        bitmapFormat:0 bytesPerRow:w*8 bitsPerPixel:32];
    [NSGraphicsContext saveGraphicsState];
    NSGraphicsContext.currentContext=[NSGraphicsContext graphicsContextWithBitmapImageRep:bitmap];
    NSAffineTransform *scale=[NSAffineTransform transform];
    [scale scaleBy:2]; [scale concat];
    draw();
    [NSGraphicsContext restoreGraphicsState];
    NSData *data=[NSData dataWithBytes:bitmap.bitmapData length:w*h*16];
    if (![data writeToFile:[@"target/film/" stringByAppendingString:name] atomically:YES]) exit(1);
}

static CGFloat label(NSString *string, CGFloat x, CGFloat size, CGFloat weight) {
    NSDictionary *attrs=@{NSFontAttributeName:[NSFont systemFontOfSize:size weight:weight],
                          NSForegroundColorAttributeName:NSColor.whiteColor};
    NSSize s=[string sizeWithAttributes:attrs];
    [string drawAtPoint:NSMakePoint(x,885-s.height/2) withAttributes:attrs];
    return x+s.width+21;
}

static void desktop(void) {
    NSURL *url=[NSURL fileURLWithPath:@"/System/Library/Desktop Pictures/Sonoma.heic"];
    CGImageSourceRef source=CGImageSourceCreateWithURL((__bridge CFURLRef)url,NULL);
    if (!source) exit(1);
    CGImageRef bg=CGImageSourceCreateImageAtIndex(source,CGImageSourceGetCount(source)-1,NULL);
    CFRelease(source);
    if (!bg) exit(1);
    CGContextDrawImage(NSGraphicsContext.currentContext.CGContext,CGRectMake(0,-350,1600,1600),bg);
    CGImageRelease(bg);
    [[NSColor colorWithWhite:0 alpha:.16] setFill]; NSRectFillUsingOperation(NSMakeRect(0,0,1600,900),NSCompositingOperationSourceOver);
    [[NSColor colorWithWhite:0 alpha:.25] setFill]; NSRectFillUsingOperation(NSMakeRect(0,870,1600,30),NSCompositingOperationSourceOver);
    CGFloat x=label(@"",20,17,NSFontWeightMedium);
    x=label(@"Finder",x,14,NSFontWeightBold);
    for (NSString *s in @[@"File",@"Edit",@"View",@"Go",@"Window",@"Help"])
        x=label(s,x,14,NSFontWeightMedium);
    label(@"9:41 AM",1524,14,NSFontWeightMedium);
    for (NSString *name in @[@"wifi",@"magnifyingglass",@"switch.2"]) {
        NSImage *symbol=[NSImage imageWithSystemSymbolName:name accessibilityDescription:nil];
        symbol=[symbol imageWithSymbolConfiguration:[NSImageSymbolConfiguration configurationWithPaletteColors:@[NSColor.whiteColor]]];
        static CGFloat pos=1408;
        CGFloat width=18*symbol.size.width/symbol.size.height;
        [symbol drawInRect:NSMakeRect(pos-width/2,876,width,18)];
        pos+=42;
    }
    for(int i=0;i<2;i++){
        NSBezierPath *rim=[NSBezierPath bezierPathWithOvalInRect:NSMakeRect(1353+i*11,877,7,16)];
        NSAffineTransform *tilt=[NSAffineTransform transform];
        [tilt translateXBy:1361 yBy:885]; [tilt rotateByDegrees:-12]; [tilt translateXBy:-1361 yBy:-885];
        [rim transformUsingAffineTransform:tilt];
        [NSColor.whiteColor setStroke]; rim.lineWidth=1.6; [rim stroke];
    }
    NSArray *apps=@[@"/System/Library/CoreServices/Finder",@"/Applications/Safari",@"Messages",@"Mail",
                    @"Maps",@"Photos",@"Notes",@"Music",@"App Store",@"System Settings",@"Utilities/Terminal"];
    CGFloat left=800-apps.count*29;
    NSBezierPath *tray=[NSBezierPath bezierPathWithRoundedRect:NSMakeRect(left-10,9,1600-2*left+20,76) xRadius:25 yRadius:25];
    [[NSColor colorWithWhite:.13 alpha:.5] setFill]; [tray fill];
    [[NSColor colorWithWhite:1 alpha:.29] setStroke]; [tray stroke];
    for(NSString *name in apps){
        NSString *file=[name hasPrefix:@"/"] ? name : [@"/System/Applications" stringByAppendingPathComponent:name];
        NSImage *icon=[NSWorkspace.sharedWorkspace iconForFile:[file stringByAppendingPathExtension:@"app"].stringByResolvingSymlinksInPath];
        [icon drawInRect:NSMakeRect(left,20,58,58)];
        left+=58;
    }
    [NSColor.whiteColor setFill];
    [[NSBezierPath bezierPathWithOvalInRect:NSMakeRect(508,15,4,4)] fill];
}

int main(int argc, char **argv) {
    @autoreleasepool {
        if (argc!=2) return 1;
        [NSApplication sharedApplication];
        NSImage *finder=[[NSImage alloc] initWithContentsOfFile:@(argv[1])];
        if (!finder || fabs(finder.size.width/finder.size.height-488./299.)>.01) {
            fprintf(stderr,"Supply a reviewed 976 × 598 Finder window PNG.\n"); return 1;
        }
        asset(@"window",488,299,^{ [finder drawInRect:NSMakeRect(0,0,488,299)]; });
        asset(@"desktop",1600,900,^{desktop();});
        for(int i=0;i<2;i++) asset(i?@"amber":@"aim",52,52,^{[reticleImage(i) drawInRect:NSMakeRect(0,0,52,52)];});
        asset(@"pointer",48,48,^{
            NSCursor *cursor=NSCursor.arrowCursor;
            NSSize size=cursor.image.size;
            NSPoint p=cursor.hotSpot;
            [cursor.image drawInRect:NSMakeRect(8-p.x,40-size.height+p.y,size.width,size.height)];
        });
    }
}
