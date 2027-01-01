// FERRO rendu/src/metal.rs · ABI de la révision ccae9c61.
#import <Metal/Metal.h>
typedef struct {
    __unsafe_unretained id<MTLDevice> gpu;
    __unsafe_unretained id<MTLLibrary> library;
    __unsafe_unretained NSString *vertex;
    __unsafe_unretained NSString *fragment;
    NSUInteger format, samples;
    uint32_t alpha;
    bool depth, color, specialize;
    int32_t material;
} FerroPipeline;

id<MTLRenderPipelineState> ferro_programme(const FerroPipeline *) NS_RETURNS_RETAINED;
id<MTLDepthStencilState> ferro_profondeur(id<MTLDevice>, NSUInteger, bool) NS_RETURNS_RETAINED;
id<MTLTexture> ferro_cible(id<MTLDevice>, NSUInteger, NSUInteger, NSUInteger,
                           NSUInteger, NSUInteger, uint32_t) NS_RETURNS_RETAINED;
