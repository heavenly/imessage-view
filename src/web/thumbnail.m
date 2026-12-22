#import <AVFoundation/AVFoundation.h>
#import <Foundation/Foundation.h>
#import <ImageIO/ImageIO.h>

static NSData *encodeJPEG(CGImageRef image, bool inlinePhoto) {
    NSMutableData *data = [NSMutableData data];
    CGImageDestinationRef destination = CGImageDestinationCreateWithData(
        (__bridge CFMutableDataRef)data, CFSTR("public.jpeg"), 1, NULL);
    if (!destination) return nil;

    NSDictionary *options = @{
        (__bridge NSString *)kCGImageDestinationLossyCompressionQuality: inlinePhoto ? @0.9 : @0.8
    };
    CGImageDestinationAddImage(destination, image, (__bridge CFDictionaryRef)options);
    bool success = CGImageDestinationFinalize(destination);
    CFRelease(destination);
    return success ? data : nil;
}

static NSData *imageThumbnail(CFURLRef url, uint32_t size, bool inlinePhoto) {
    CGImageSourceRef source = CGImageSourceCreateWithURL(url, NULL);
    if (!source) return nil;

    NSDictionary *options = @{
        (__bridge NSString *)kCGImageSourceShouldCache: @NO,
        (__bridge NSString *)kCGImageSourceCreateThumbnailFromImageAlways: @YES,
        (__bridge NSString *)kCGImageSourceCreateThumbnailWithTransform: @YES,
        (__bridge NSString *)kCGImageSourceThumbnailMaxPixelSize: @(size)
    };
    size_t index = 0;
    if (@available(macOS 10.14, *)) {
        index = CGImageSourceGetPrimaryImageIndex(source);
    }
    if (inlinePhoto) {
        NSString *type = (__bridge NSString *)CGImageSourceGetType(source);
        NSDictionary *properties = CFBridgingRelease(CGImageSourceCopyPropertiesAtIndex(source, index, NULL));
        if (!properties || CGImageSourceGetCount(source) != 1 ||
            ![@[@"public.jpeg", @"public.heic", @"public.heif", @"public.png"] containsObject:type] ||
            [properties[(__bridge NSString *)kCGImagePropertyHasAlpha] boolValue]) {
            CFRelease(source);
            return nil;
        }
    }
    CGImageRef image = CGImageSourceCreateThumbnailAtIndex(
        source, index, (__bridge CFDictionaryRef)options);
    CFRelease(source);
    if (!image) return nil;

    NSData *data = encodeJPEG(image, inlinePhoto);
    CGImageRelease(image);
    return data;
}

static NSData *videoThumbnail(NSURL *url, uint32_t size) {
    AVURLAsset *asset = [AVURLAsset URLAssetWithURL:url options:nil];
    AVAssetImageGenerator *generator = [AVAssetImageGenerator assetImageGeneratorWithAsset:asset];
    generator.maximumSize = CGSizeMake(size, size);
    generator.appliesPreferredTrackTransform = YES;
    generator.requestedTimeToleranceBefore = kCMTimeZero;
    generator.requestedTimeToleranceAfter = kCMTimeZero;

    // Match the existing poster time, then try the first frame for shorter clips.
    for (NSValue *time in @[[NSValue valueWithCMTime:CMTimeMake(1, 2)],
                             [NSValue valueWithCMTime:kCMTimeZero]]) {
        dispatch_semaphore_t done = dispatch_semaphore_create(0);
        __block NSData *jpeg = nil;
        [generator generateCGImagesAsynchronouslyForTimes:@[time]
            completionHandler:^(__unused CMTime requested, CGImageRef frame, __unused CMTime actual,
                                AVAssetImageGeneratorResult result, __unused NSError *error) {
                if (result == AVAssetImageGeneratorSucceeded && frame) jpeg = encodeJPEG(frame, false);
                dispatch_semaphore_signal(done);
            }];
        if (dispatch_semaphore_wait(done, dispatch_time(DISPATCH_TIME_NOW, 5 * NSEC_PER_SEC))) {
            [generator cancelAllCGImageGeneration];
            return nil;
        }
        if (jpeg) return jpeg;
    }
    return nil;
}

CFDataRef imessage_create_thumbnail(CFURLRef url, bool isVideo, uint32_t size, bool inlinePhoto) {
    @autoreleasepool {
        NSData *jpeg = isVideo ? videoThumbnail((__bridge NSURL *)url, size)
                               : imageThumbnail(url, size, inlinePhoto);
        return (__bridge_retained CFDataRef)jpeg;
    }
}
