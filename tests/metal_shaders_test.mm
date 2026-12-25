// Compiles the Metal shader text embedded in the macOS backend, which the engine only does when the game starts.
// Usage: metal_shaders_test <source>...  (each holding one or more @R"METAL( ... )METAL" literals)
#import <Foundation/Foundation.h>
#import <Metal/Metal.h>
#include <cstdio>

int main(int argc, char** argv)
{
    @autoreleasepool {
        id<MTLDevice> device = MTLCreateSystemDefaultDevice();
        if (!device) {
            printf("::warning::metal_shaders_test skipped: no Metal device\n");
            return 0;
        }
        int failed = 0, compiled = 0;
        for (int i = 1; i < argc; ++i) {
            NSString* text = [NSString stringWithContentsOfFile:@(argv[i]) encoding:NSUTF8StringEncoding error:nil];
            if (!text) { fprintf(stderr, "cannot read %s\n", argv[i]); return 1; }
            NSArray<NSString*>* parts = [text componentsSeparatedByString:@"@R\"METAL("];
            if (parts.count < 2) { fprintf(stderr, "no shader text in %s\n", argv[i]); return 1; }
            for (NSUInteger p = 1; p < parts.count; ++p) {
                NSString* source = [parts[p] componentsSeparatedByString:@")METAL\""][0];
                NSError* err = nil;
                // options:nil and no macros, as the engine compiles it
                id<MTLLibrary> lib = [device newLibraryWithSource:source options:nil error:&err];
                if (!lib) {
                    fprintf(stderr, "%s: %s\n", argv[i], err.localizedDescription.UTF8String);
                    failed = 1;
                    continue;
                }
                ++compiled;
                // the post passes that need no vertex layout and no framebuffer fetch: also build their pipelines
                for (NSString* name in @[ @"composite", @"fxaa_pass" ]) {
                    if (![lib.functionNames containsObject:name]) continue;
                    MTLRenderPipelineDescriptor* pd = [[MTLRenderPipelineDescriptor alloc] init];
                    pd.vertexFunction = [lib newFunctionWithName:@"post_vs"];
                    pd.fragmentFunction = [lib newFunctionWithName:name];
                    pd.colorAttachments[0].pixelFormat = MTLPixelFormatBGRA8Unorm;
                    if (![device newRenderPipelineStateWithDescriptor:pd error:&err]) {
                        fprintf(stderr, "%s: pipeline %s: %s\n", argv[i], name.UTF8String, err.localizedDescription.UTF8String);
                        failed = 1;
                    }
                }
            }
        }
        printf("metal_shaders_test: %d shader libraries compiled%s\n", compiled, failed ? ", with failures" : " ok");
        return failed || compiled == 0;
    }
}
