#import <AppKit/AppKit.h>

extern bool rp_access(bool);
extern bool rp_capture_access(bool);
extern void rp_command(int32_t);

@interface RPSetup : NSObject <NSWindowDelegate>
@property(nonatomic,strong) NSPanel *panel;
@property(nonatomic,strong) NSButton *control;
@property(nonatomic,strong) NSButton *capture;
@property(nonatomic,strong) NSButton *demo;
@property(nonatomic,strong) NSTextField *hint;
@end

@implementation RPSetup
- (NSTextField *)label:(NSString *)title frame:(NSRect)frame size:(CGFloat)points bold:(BOOL)bold {
    NSTextField *field=[NSTextField wrappingLabelWithString:title];
    field.frame=frame;
    field.font=[NSFont systemFontOfSize:points weight:bold?NSFontWeightSemibold:NSFontWeightRegular];
    field.textColor=bold ? NSColor.labelColor : NSColor.secondaryLabelColor;
    [self.panel.contentView addSubview:field];
    return field;
}
- (NSButton *)button:(NSString *)title command:(NSInteger)command frame:(NSRect)frame {
    NSButton *b=[NSButton buttonWithTitle:title target:self action:@selector(handle:)];
    b.tag=command;
    b.frame=frame;
    [self.panel.contentView addSubview:b];
    return b;
}
- (void)handle:(NSButton *)sender {
    if (sender.tag==10 || sender.tag==3) [self.panel orderOut:nil];
    rp_command((int32_t)sender.tag);
}
- (void)refresh {
    BOOL control=rp_access(false),capture=rp_capture_access(false);
    self.control.title=control ? @"Settings…" : @"Enable…";
    self.capture.title=capture ? @"Settings…" : @"Enable…";
    for (NSButton *button in @[self.control,self.capture]) {
        BOOL ready=(button==self.control ? control : capture);
        button.image=[NSImage imageWithSystemSymbolName:ready?@"checkmark.circle.fill":@"arrow.up.forward"
            accessibilityDescription:ready?@"Enabled":@"Open settings"];
        button.imagePosition=NSImageLeading;
        button.contentTintColor=ready?NSColor.systemGreenColor:nil;
    }
    self.demo.enabled=capture;
    self.hint.stringValue=control && capture ?
        @"Ready. Try the split, then drag a Finder title bar through either ring." :
        capture ? @"You can preview Finder now. Enable Window Control to move it." :
        @"Turn on Rune Portal in Screen & System Audio Recording. Choose Quit & Reopen if asked.";
}
- (void)windowDidBecomeKey:(NSNotification *)note { [self refresh]; }
- (instancetype)init {
    if (!(self=[super init])) return nil;
    self.panel=[[NSPanel alloc] initWithContentRect:NSMakeRect(0,0,500,372)
        styleMask:NSWindowStyleMaskTitled | NSWindowStyleMaskClosable | NSWindowStyleMaskFullSizeContentView
        backing:NSBackingStoreBuffered defer:NO];
    self.panel.releasedWhenClosed=NO;
    self.panel.delegate=self;
    self.panel.title=@"Rune Portal Setup";
    self.panel.titleVisibility=NSWindowTitleHidden;
    self.panel.titlebarAppearsTransparent=YES;
    self.panel.hidesOnDeactivate=YES;
    self.panel.level=NSStatusWindowLevel+1;
    self.panel.becomesKeyOnlyIfNeeded=NO;
    [self.panel center];
    NSImageView *icon=[NSImageView imageViewWithImage:NSApp.applicationIconImage];
    icon.frame=NSMakeRect(24,277,64,64);
    [self.panel.contentView addSubview:icon];
    [self label:@"Set up Rune Portal" frame:NSMakeRect(98,303,370,31) size:23 bold:YES];
    [self label:@"Reopen setup from the two rings in the menu bar." frame:NSMakeRect(99,279,380,23) size:13 bold:NO];
    for (int i=0;i<2;++i) {
        CGFloat y=252-i*76;
        NSBox *rule=[[NSBox alloc] initWithFrame:NSMakeRect(30,y+10,440,1)];
        rule.boxType=NSBoxSeparator;
        [self.panel.contentView addSubview:rule];
        [self label:i?@"Split Preview":@"Window Control" frame:NSMakeRect(30,y-18,310,21) size:15 bold:YES];
        [self label:i?@"Shows live window content in both rings. Images stay in memory. No audio is recorded.":
            @"Lets Rune Portal move windows. Choose Finder to try it with just one app."
            frame:NSMakeRect(30,y-57,312,39) size:13 bold:NO];
        NSButton *b=[self button:@"Enable…" command:i?5:4 frame:NSMakeRect(353,y-37,120,34)];
        [b setAccessibilityLabel:i?@"Split Preview settings":@"Window Control settings"];
        if (i) self.capture=b; else self.control=b;
    }
    self.hint=[self label:@"" frame:NSMakeRect(30,65,440,41) size:13 bold:NO];
    [self button:@"Practice Without Permissions" command:3 frame:NSMakeRect(25,19,239,37)];
    self.demo=[self button:@"Try Finder Split" command:10 frame:NSMakeRect(309,19,166,37)];
    self.demo.keyEquivalent=@"\r";
    return self;
}
@end

void rp_setup(void) {
    static RPSetup *setup;
    if (!setup) setup=[RPSetup new];
    [setup refresh];
    [NSApp activate];
    [setup.panel makeKeyAndOrderFront:nil];
}
