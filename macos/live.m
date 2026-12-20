#import <ScreenCaptureKit/ScreenCaptureKit.h>
#import <CoreMedia/CoreMedia.h>
#import <CoreVideo/CoreVideo.h>

extern void rp_video(uint64_t token, const uint8_t *bytes, uint32_t width, uint32_t height, size_t stride);

@interface RPFeed : NSObject <SCStreamOutput, SCStreamDelegate>
@property(nonatomic) uint64_t token;
@end
@implementation RPFeed
- (void)stream:(SCStream *)stream didOutputSampleBuffer:(CMSampleBufferRef)sample ofType:(SCStreamOutputType)type {
    if (type != SCStreamOutputTypeScreen || !CMSampleBufferIsValid(sample)) return;
    CFArrayRef attachments = CMSampleBufferGetSampleAttachmentsArray(sample,false);
    if (!attachments || !CFArrayGetCount(attachments)) return;
    NSDictionary *info = (__bridge NSDictionary *)CFArrayGetValueAtIndex(attachments,0);
    if ([info[SCStreamFrameInfoStatus] integerValue] != SCFrameStatusComplete) return;
    CVPixelBufferRef buffer = CMSampleBufferGetImageBuffer(sample);
    if (!buffer || CVPixelBufferGetPixelFormatType(buffer) != kCVPixelFormatType_32BGRA ||
        CVPixelBufferLockBaseAddress(buffer,kCVPixelBufferLock_ReadOnly) != kCVReturnSuccess) return;
    rp_video(self.token,CVPixelBufferGetBaseAddress(buffer),(uint32_t)CVPixelBufferGetWidth(buffer),
        (uint32_t)CVPixelBufferGetHeight(buffer),CVPixelBufferGetBytesPerRow(buffer));
    CVPixelBufferUnlockBaseAddress(buffer,kCVPixelBufferLock_ReadOnly);
}
- (void)stream:(SCStream *)stream didStopWithError:(NSError *)error {
    NSLog(@"Rune Portal: live preview ended (%ld)",(long)error.code);
}
@end

// Main-thread ownership. The output queue can finish a frame after stop;
// the generation check on the Rust side discards it.
static SCStream *active;
static RPFeed *feed;
void rp_stop_live(void) {
    SCStream *old = active;
    active = nil;
    feed = nil;
    [old stopCaptureWithCompletionHandler:nil];
}
void rp_start_live(SCContentFilter *filter, CGSize size, uint64_t token) {
    if (size.width < 1 || size.height < 1) return;
    SCStreamConfiguration *config = [SCStreamConfiguration new];
    config.showsCursor = NO;
    config.capturesAudio = NO;
    config.ignoreShadowsSingleWindow = YES;
    config.scalesToFit = YES;
    config.pixelFormat = kCVPixelFormatType_32BGRA;
    config.colorSpaceName = kCGColorSpaceSRGB;
    config.minimumFrameInterval = CMTimeMake(1,30);
    config.queueDepth = 3;
    CGFloat scale = MIN(MAX(1,filter.pointPixelScale),2560.0/MAX(size.width,size.height));
    config.width = MAX(2,round(size.width*scale));
    config.height = MAX(2,round(size.height*scale));
    RPFeed *output = [RPFeed new];
    output.token = token;
    SCStream *stream = [[SCStream alloc] initWithFilter:filter configuration:config delegate:output];
    dispatch_queue_t queue = dispatch_queue_create("local.rune-portal.frames",DISPATCH_QUEUE_SERIAL);
    NSError *error = nil;
    if (![stream addStreamOutput:output type:SCStreamOutputTypeScreen sampleHandlerQueue:queue error:&error]) return;
    active = stream;
    feed = output;
    [stream startCaptureWithCompletionHandler:^(NSError *err) {
        dispatch_async(dispatch_get_main_queue(), ^{
            if (stream != active) [stream stopCaptureWithCompletionHandler:nil];
            else if (err) {
                NSLog(@"Rune Portal: using static preview (%ld)",(long)err.code);
                rp_stop_live();
            }
        });
    }];
}
