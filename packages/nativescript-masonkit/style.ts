import './core-host';
export * from '@triniwiz/mason-core/style';

// Marker blocks preserved for tools/scripts/style-keys/generate.mjs (--check)
// and tools/testing/mason-test-kit/style-keys.ts.
enum StyleKeys {
  // <style-keys:offsets> generated from tools/scripts/style-keys/style-keys.schema, run `npm run gen:style-keys`
  STYLE_BUFFER_SIZE = 920,

  CALC_TYPE = 10, // calc() mixing % with a length: VALUE is the percent (a fraction), *_CALC_LENGTH the length
  DISPLAY_MODE_CONTENTS = 4, // display: contents
  TABLE_PART_TABLE = 1,
  TABLE_PART_HEADER_GROUP = 2,
  TABLE_PART_ROW_GROUP = 3,
  TABLE_PART_FOOTER_GROUP = 4,
  TABLE_PART_ROW = 5,
  TABLE_PART_CELL = 6,
  TABLE_PART_CAPTION = 7,
  TABLE_PART_COLUMN = 8,
  TABLE_PART_COLUMN_GROUP = 9,
  TABLE_COLLAPSE = 1, // border-collapse: collapse
  TABLE_CAPTION_BOTTOM = 2, // caption-side: bottom
  TABLE_FIXED = 4, // table-layout: fixed
  TABLE_CELLS_MIDDLE = 8, // cells without a vertical-align are centred, as in an HTML table
  OUTLINE_STYLE_AUTO = 1,
  OUTLINE_STYLE_NONE = 10, // written by the author; 0 is unset and keeps the focus ring
  SCROLL_SNAP_X = 1,
  SCROLL_SNAP_Y = 2,
  SCROLL_SNAP_BOTH = 3,
  SCROLL_SNAP_BLOCK = 4,
  SCROLL_SNAP_INLINE = 5,
  SCROLL_SNAP_MANDATORY = 16,
  STACKING_Z_INDEX = 1, // a z-index other than auto
  STACKING_ISOLATE = 2, // isolation: isolate
  CONTAIN_INLINE_SIZE = 1, // its content doesn't set its width
  CONTAIN_BLOCK_SIZE = 2, // nor its height
  SPACE_PRESERVE = 1, // transform-style: preserve-3d
  SPACE_HIDDEN_BACK = 2, // backface-visibility: hidden
  SPACE_ORIGIN = 4, // perspective-origin is set
  SPACE_TRANSFORMED = 8, // has a transform, set by the platform

  DISPLAY = 0,
  POSITION = 1,
  DIRECTION = 2,
  FLEX_DIRECTION = 3,
  FLEX_WRAP = 4,
  OVERFLOW_X = 5,
  OVERFLOW_Y = 6,

  ALIGN_ITEMS = 7,
  ALIGN_SELF = 8,
  ALIGN_CONTENT = 9,

  JUSTIFY_ITEMS = 10,
  JUSTIFY_SELF = 11,
  JUSTIFY_CONTENT = 12,

  // Each box side group: four types, then four values.
  INSET_LEFT_TYPE = 13,
  INSET_RIGHT_TYPE = 14,
  INSET_TOP_TYPE = 15,
  INSET_BOTTOM_TYPE = 16,
  INSET_LEFT_VALUE = 17, // f32 (17-20)
  INSET_RIGHT_VALUE = 21, // f32 (21-24)
  INSET_TOP_VALUE = 25, // f32 (25-28)
  INSET_BOTTOM_VALUE = 29, // f32 (29-32)

  MARGIN_LEFT_TYPE = 33,
  MARGIN_RIGHT_TYPE = 34,
  MARGIN_TOP_TYPE = 35,
  MARGIN_BOTTOM_TYPE = 36,
  MARGIN_LEFT_VALUE = 37, // f32 (37-40)
  MARGIN_RIGHT_VALUE = 41, // f32 (41-44)
  MARGIN_TOP_VALUE = 45, // f32 (45-48)
  MARGIN_BOTTOM_VALUE = 49, // f32 (49-52)

  PADDING_LEFT_TYPE = 53,
  PADDING_RIGHT_TYPE = 54,
  PADDING_TOP_TYPE = 55,
  PADDING_BOTTOM_TYPE = 56,
  PADDING_LEFT_VALUE = 57, // f32 (57-60)
  PADDING_RIGHT_VALUE = 61, // f32 (61-64)
  PADDING_TOP_VALUE = 65, // f32 (65-68)
  PADDING_BOTTOM_VALUE = 69, // f32 (69-72)

  BORDER_LEFT_TYPE = 73,
  BORDER_RIGHT_TYPE = 74,
  BORDER_TOP_TYPE = 75,
  BORDER_BOTTOM_TYPE = 76,
  BORDER_LEFT_VALUE = 77, // f32 (77-80)
  BORDER_RIGHT_VALUE = 81, // f32 (81-84)
  BORDER_TOP_VALUE = 85, // f32 (85-88)
  BORDER_BOTTOM_VALUE = 89, // f32 (89-92)

  FLEX_GROW = 93, // f32 (93-96)
  FLEX_SHRINK = 97, // f32 (97-100)

  FLEX_BASIS_TYPE = 101,
  FLEX_BASIS_VALUE = 102, // f32 (102-105)

  WIDTH_TYPE = 106,
  HEIGHT_TYPE = 107,
  WIDTH_VALUE = 108, // f32 (108-111)
  HEIGHT_VALUE = 112, // f32 (112-115)

  MIN_WIDTH_TYPE = 116,
  MIN_HEIGHT_TYPE = 117,
  MIN_WIDTH_VALUE = 118, // f32 (118-121)
  MIN_HEIGHT_VALUE = 122, // f32 (122-125)

  MAX_WIDTH_TYPE = 126,
  MAX_HEIGHT_TYPE = 127,
  MAX_WIDTH_VALUE = 128, // f32 (128-131)
  MAX_HEIGHT_VALUE = 132, // f32 (132-135)

  GAP_ROW_TYPE = 136,
  GAP_COLUMN_TYPE = 137,
  GAP_ROW_VALUE = 138, // f32 (138-141)
  GAP_COLUMN_VALUE = 142, // f32 (142-145)

  ASPECT_RATIO = 146, // f32 (146-149)
  GRID_AUTO_FLOW = 150,
  GRID_COLUMN_START_TYPE = 151,
  GRID_COLUMN_END_TYPE = 152,
  GRID_ROW_START_TYPE = 153,
  GRID_ROW_END_TYPE = 154,
  GRID_COLUMN_START_VALUE = 155, // f32 (155-158)
  GRID_COLUMN_END_VALUE = 159, // f32 (159-162)
  GRID_ROW_START_VALUE = 163, // f32 (163-166)
  GRID_ROW_END_VALUE = 167, // f32 (167-170)
  SCROLLBAR_WIDTH = 171, // f32 (171-174)
  ALIGN = 175,
  BOX_SIZING = 176,
  OVERFLOW = 177,
  TABLE_PART = 178, // TABLE_PART_*, with a display of block
  ITEM_IS_REPLACED = 179,
  DISPLAY_MODE = 180,
  FORCE_INLINE = 181,
  MIN_CONTENT_WIDTH = 182, // f32 (182-185)
  MIN_CONTENT_HEIGHT = 186, // f32 (186-189)
  MAX_CONTENT_WIDTH = 190, // f32 (190-193)
  MAX_CONTENT_HEIGHT = 194, // f32 (194-197)

  BORDER_LEFT_STYLE = 198,
  BORDER_RIGHT_STYLE = 199,
  BORDER_TOP_STYLE = 200,
  BORDER_BOTTOM_STYLE = 201,

  BORDER_LEFT_COLOR = 202, // u32 (202-205)
  BORDER_RIGHT_COLOR = 206, // u32 (206-209)
  BORDER_TOP_COLOR = 210, // u32 (210-213)
  BORDER_BOTTOM_COLOR = 214, // u32 (214-217)

  // Elliptical radii: eight types, eight values, then four squircle exponents.
  BORDER_RADIUS_TOP_LEFT_X_TYPE = 218,
  BORDER_RADIUS_TOP_LEFT_Y_TYPE = 219,
  BORDER_RADIUS_TOP_RIGHT_X_TYPE = 220,
  BORDER_RADIUS_TOP_RIGHT_Y_TYPE = 221,
  BORDER_RADIUS_BOTTOM_RIGHT_X_TYPE = 222,
  BORDER_RADIUS_BOTTOM_RIGHT_Y_TYPE = 223,
  BORDER_RADIUS_BOTTOM_LEFT_X_TYPE = 224,
  BORDER_RADIUS_BOTTOM_LEFT_Y_TYPE = 225,
  BORDER_RADIUS_TOP_LEFT_X_VALUE = 226, // f32 (226-229)
  BORDER_RADIUS_TOP_LEFT_Y_VALUE = 230, // f32 (230-233)
  BORDER_RADIUS_TOP_RIGHT_X_VALUE = 234, // f32 (234-237)
  BORDER_RADIUS_TOP_RIGHT_Y_VALUE = 238, // f32 (238-241)
  BORDER_RADIUS_BOTTOM_RIGHT_X_VALUE = 242, // f32 (242-245)
  BORDER_RADIUS_BOTTOM_RIGHT_Y_VALUE = 246, // f32 (246-249)
  BORDER_RADIUS_BOTTOM_LEFT_X_VALUE = 250, // f32 (250-253)
  BORDER_RADIUS_BOTTOM_LEFT_Y_VALUE = 254, // f32 (254-257)
  BORDER_RADIUS_TOP_LEFT_EXPONENT = 258, // f32 (258-261)
  BORDER_RADIUS_TOP_RIGHT_EXPONENT = 262, // f32 (262-265)
  BORDER_RADIUS_BOTTOM_RIGHT_EXPONENT = 266, // f32 (266-269)
  BORDER_RADIUS_BOTTOM_LEFT_EXPONENT = 270, // f32 (270-273)

  FLOAT = 274,
  CLEAR = 275,
  OBJECT_FIT = 276,

  FONT_METRICS_ASCENT_OFFSET = 277, // f32 (277-280)
  FONT_METRICS_DESCENT_OFFSET = 281, // f32 (281-284)
  FONT_METRICS_X_HEIGHT_OFFSET = 285, // f32 (285-288)
  FONT_METRICS_LEADING_OFFSET = 289, // f32 (289-292)
  FONT_METRICS_CAP_HEIGHT_OFFSET = 293, // f32 (293-296)
  VERTICAL_ALIGN_OFFSET_OFFSET = 297, // f32 (297-300)
  VERTICAL_ALIGN_IS_PERCENT_OFFSET = 301,
  VERTICAL_ALIGN_ENUM_OFFSET = 302,
  VERTICAL_ALIGN_SET = 303, // written by the author
  FIRST_BASELINE_OFFSET = 306, // f32 (306-309)
  Z_INDEX = 310, // i32 (310-313)
  ITEM_IS_LIST = 314,
  ITEM_IS_LIST_ITEM = 315,
  LIST_STYLE_POSITION = 316,
  LIST_STYLE_TYPE = 317,
  LIST_STYLE_POSITION_STATE = 318,
  LIST_STYLE_TYPE_STATE = 319,
  REF_COUNT = 320, // u32 (320-323), copy-on-write share count

  // Inherited text fields. A *_STATE byte is nonzero once the node sets the field.
  FONT_COLOR = 324, // u32 (324-327)
  FONT_COLOR_STATE = 328,
  FONT_SIZE = 329, // f32 (329-332)
  FONT_SIZE_TYPE = 333,
  FONT_SIZE_STATE = 334,
  FONT_WEIGHT = 335, // i32 (335-338)
  FONT_WEIGHT_STATE = 339,
  FONT_STYLE_SLANT = 340, // i32 (340-343)
  FONT_STYLE_TYPE = 344,
  FONT_STYLE_STATE = 345,
  FONT_FAMILY_STATE = 346,
  FONT_RESOLVED_DIRTY = 347,
  BACKGROUND_COLOR = 348, // u32 (348-351)
  BACKGROUND_COLOR_STATE = 352,
  BACKGROUND_COLOR_TYPE = 353,
  DECORATION_LINE = 354,
  DECORATION_LINE_STATE = 355,
  DECORATION_COLOR = 356, // u32 (356-359)
  DECORATION_COLOR_STATE = 360,
  DECORATION_STYLE = 361,
  DECORATION_STYLE_STATE = 362,
  LETTER_SPACING = 363, // f32 (363-366)
  LETTER_SPACING_STATE = 367,
  TEXT_WRAP = 368,
  TEXT_WRAP_STATE = 369,
  WHITE_SPACE = 370,
  WHITE_SPACE_STATE = 371,
  TEXT_TRANSFORM = 372,
  TEXT_TRANSFORM_STATE = 373,
  TEXT_ALIGN = 374,
  TEXT_ALIGN_STATE = 375,
  TEXT_JUSTIFY = 376,
  TEXT_JUSTIFY_STATE = 377,
  TEXT_INDENT = 378, // f32 (378-381)
  TEXT_INDENT_TYPE = 382, // 0 px, 1 %
  TEXT_INDENT_STATE = 383,
  LINE_HEIGHT = 384, // f32 (384-387)
  LINE_HEIGHT_STATE = 388,
  LINE_HEIGHT_TYPE = 389,
  DECORATION_THICKNESS = 390, // f32 (390-393)
  DECORATION_THICKNESS_STATE = 394,
  TEXT_SHADOW_STATE = 395,
  TEXT_OVERFLOW = 396,
  TEXT_OVERFLOW_STATE = 397,

  // Which StateKeys a pseudo-class buffer sets explicitly (same bit layout).
  PSEUDO_SET_MASK_LOW = 398, // i64 (398-405)
  PSEUDO_SET_MASK_HIGH = 406, // i64 (406-413)

  GRID_LANES_DIRECTION = 414, // 0 normal, 1 row, 2 column
  FIT_TOLERANCE_TYPE = 415, // 0 normal (1em), 1 length, 2 percent, 3 infinite
  STACKING = 416, // STACKING_* bits
  CONTAIN = 417, // CONTAIN_* bits
  MIX_BLEND_MODE = 418, // index into the CSS blend mode list
  FONT_VARIANT_NUMERIC = 419, // bitmask
  FONT_VARIANT_NUMERIC_STATE = 420,

  // Up to six inline transform ops, or a full matrix.
  TRANSFORM_COUNT = 422, // number of inline ops (0-6)
  TRANSFORM_FLAGS = 423, // bit 0 HAS_MATRIX, bit 1 IS_3D
  TRANSFORM_OP_0 = 424, // bytes(12) (424-435), type(u8) + pad(3) + a(f32) + b(f32)
  TRANSFORM_OP_1 = 436, // bytes(12) (436-447)
  TRANSFORM_OP_2 = 448, // bytes(12) (448-459)
  TRANSFORM_OP_3 = 460, // bytes(12) (460-471)
  TRANSFORM_OP_4 = 472, // bytes(12) (472-483)
  TRANSFORM_OP_5 = 484, // bytes(12) (484-495)
  TRANSFORM_MATRIX = 496, // bytes(64) (496-559), 16 x f32, 4x4 column-major

  OBJECT_POSITION_X_TYPE = 560, // 0 px, 1 %, 2 keyword
  OBJECT_POSITION_Y_TYPE = 561,
  OBJECT_POSITION_X_VALUE = 562, // f32 (562-565)
  OBJECT_POSITION_Y_VALUE = 566, // f32 (566-569)
  OBJECT_POSITION_STATE = 570,
  WRITING_MODE = 571,
  WRITING_MODE_STATE = 572,
  UNICODE_BIDI = 573,
  UNICODE_BIDI_STATE = 574,
  HYPHENS = 575,
  HYPHENS_STATE = 576,
  CARET_COLOR = 577, // u32 (577-580)
  CARET_COLOR_STATE = 581,
  WORD_SPACING = 582, // f32 (582-585)
  WORD_SPACING_TYPE = 586, // 0 px, 1 %, 2 normal
  WORD_SPACING_STATE = 587,
  FONT_STRETCH = 588, // i32 (588-591), percentage x 100
  FONT_STRETCH_STATE = 592,
  LINE_CLAMP = 593, // i32 (593-596), max lines, 0 none
  LINE_CLAMP_STATE = 597,
  TRANSFORM_ORIGIN_X_TYPE = 598, // 0 px, 1 %
  TRANSFORM_ORIGIN_Y_TYPE = 599,
  TRANSFORM_ORIGIN_X_VALUE = 600, // f32 (600-603)
  TRANSFORM_ORIGIN_Y_VALUE = 604, // f32 (604-607)
  TRANSFORM_ORIGIN_STATE = 608,
  TEXT_ORIENTATION = 609, // 0 mixed, 1 upright, 2 sideways
  TEXT_ORIENTATION_STATE = 610,

  // CSS logical properties, mapped onto physical sides by the box's writing mode and direction.
  // A group's ORDER bytes are its physical slots (top, right, bottom, left; sizes: width, height,
  // min-width, min-height, max-width, max-height) then its logical ones in the order below: 0
  // never written, else the write's LOGICAL_SEQ stamp. A logical value applies to the side it
  // maps to when it was written after that side's physical one. Types are the physical group's.
  LOGICAL_SEQ = 611,
  MARGIN_ORDER = 612, // bytes(8) (612-619)
  MARGIN_BLOCK_START_TYPE = 620,
  MARGIN_INLINE_END_TYPE = 621,
  MARGIN_BLOCK_END_TYPE = 622,
  MARGIN_INLINE_START_TYPE = 623,
  MARGIN_BLOCK_START_VALUE = 624, // f32 (624-627)
  MARGIN_INLINE_END_VALUE = 628, // f32 (628-631)
  MARGIN_BLOCK_END_VALUE = 632, // f32 (632-635)
  MARGIN_INLINE_START_VALUE = 636, // f32 (636-639)
  PADDING_ORDER = 640, // bytes(8) (640-647)
  PADDING_BLOCK_START_TYPE = 648,
  PADDING_INLINE_END_TYPE = 649,
  PADDING_BLOCK_END_TYPE = 650,
  PADDING_INLINE_START_TYPE = 651,
  PADDING_BLOCK_START_VALUE = 652, // f32 (652-655)
  PADDING_INLINE_END_VALUE = 656, // f32 (656-659)
  PADDING_BLOCK_END_VALUE = 660, // f32 (660-663)
  PADDING_INLINE_START_VALUE = 664, // f32 (664-667)
  INSET_ORDER = 668, // bytes(8) (668-675)
  INSET_BLOCK_START_TYPE = 676,
  INSET_INLINE_END_TYPE = 677,
  INSET_BLOCK_END_TYPE = 678,
  INSET_INLINE_START_TYPE = 679,
  INSET_BLOCK_START_VALUE = 680, // f32 (680-683)
  INSET_INLINE_END_VALUE = 684, // f32 (684-687)
  INSET_BLOCK_END_VALUE = 688, // f32 (688-691)
  INSET_INLINE_START_VALUE = 692, // f32 (692-695)
  SIZE_ORDER = 696, // bytes(12) (696-707)
  INLINE_SIZE_TYPE = 708,
  BLOCK_SIZE_TYPE = 709,
  MIN_INLINE_SIZE_TYPE = 710,
  MIN_BLOCK_SIZE_TYPE = 711,
  MAX_INLINE_SIZE_TYPE = 712,
  MAX_BLOCK_SIZE_TYPE = 713,
  INLINE_SIZE_VALUE = 714, // f32 (714-717)
  BLOCK_SIZE_VALUE = 718, // f32 (718-721)
  MIN_INLINE_SIZE_VALUE = 722, // f32 (722-725)
  MIN_BLOCK_SIZE_VALUE = 726, // f32 (726-729)
  MAX_INLINE_SIZE_VALUE = 730, // f32 (730-733)
  MAX_BLOCK_SIZE_VALUE = 734, // f32 (734-737)
  TEXT_COMBINE_UPRIGHT = 738, // 0 none, 1 all, 2-4 digits (that many)
  TEXT_COMBINE_UPRIGHT_STATE = 739,
  TEXT_SPACING_TRIM = 740, // 0 normal, 1 space-all, 2 space-first, 3 trim-start, 4 trim-both, 5 trim-all, 6 auto
  TEXT_SPACING_TRIM_STATE = 741,
  VISIBILITY = 742, // 0 visible, 1 hidden, 2 collapse

  // calc() mixing % with a length: the slot's type is CALC_TYPE, its VALUE the percent as a
  // fraction and this the length.
  INSET_LEFT_CALC_LENGTH = 744, // f32 (744-747)
  INSET_RIGHT_CALC_LENGTH = 748, // f32 (748-751)
  INSET_TOP_CALC_LENGTH = 752, // f32 (752-755)
  INSET_BOTTOM_CALC_LENGTH = 756, // f32 (756-759)
  MARGIN_LEFT_CALC_LENGTH = 760, // f32 (760-763)
  MARGIN_RIGHT_CALC_LENGTH = 764, // f32 (764-767)
  MARGIN_TOP_CALC_LENGTH = 768, // f32 (768-771)
  MARGIN_BOTTOM_CALC_LENGTH = 772, // f32 (772-775)
  PADDING_LEFT_CALC_LENGTH = 776, // f32 (776-779)
  PADDING_RIGHT_CALC_LENGTH = 780, // f32 (780-783)
  PADDING_TOP_CALC_LENGTH = 784, // f32 (784-787)
  PADDING_BOTTOM_CALC_LENGTH = 788, // f32 (788-791)
  FLEX_BASIS_CALC_LENGTH = 792, // f32 (792-795)
  WIDTH_CALC_LENGTH = 796, // f32 (796-799)
  HEIGHT_CALC_LENGTH = 800, // f32 (800-803)
  MIN_WIDTH_CALC_LENGTH = 804, // f32 (804-807)
  MIN_HEIGHT_CALC_LENGTH = 808, // f32 (808-811)
  MAX_WIDTH_CALC_LENGTH = 812, // f32 (812-815)
  MAX_HEIGHT_CALC_LENGTH = 816, // f32 (816-819)
  GAP_ROW_CALC_LENGTH = 820, // f32 (820-823)
  GAP_COLUMN_CALC_LENGTH = 824, // f32 (824-827)
  FIT_TOLERANCE_VALUE = 828, // f32 (828-831)
  ORDER = 832, // i32 (832-835)
  OUTLINE_WIDTH = 836, // f32 (836-839)
  OUTLINE_COLOR = 840, // u32 (840-843), the unset color follows the text
  OUTLINE_OFFSET = 844, // f32 (844-847)
  OUTLINE_STYLE = 848, // as BORDER_*_STYLE and OUTLINE_STYLE_*
  SCROLL_SNAP_TYPE = 849, // SCROLL_SNAP_* axis codes, | SCROLL_SNAP_MANDATORY
  SCROLL_SNAP_ALIGN = 850, // block in bits 0-1, inline in 2-3 (0 none, 1 start, 2 center, 3 end), 0x10 scroll-snap-stop: always
  SCROLL_PADDING_PERCENT = 851, // bit per side (top, right, bottom, left): its value is a fraction
  SCROLL_PADDING_TOP = 852, // f32 (852-855)
  SCROLL_PADDING_RIGHT = 856, // f32 (856-859)
  SCROLL_PADDING_BOTTOM = 860, // f32 (860-863)
  SCROLL_PADDING_LEFT = 864, // f32 (864-867)
  SCROLL_MARGIN_TOP = 868, // f32 (868-871)
  SCROLL_MARGIN_RIGHT = 872, // f32 (872-875)
  SCROLL_MARGIN_BOTTOM = 876, // f32 (876-879)
  SCROLL_MARGIN_LEFT = 880, // f32 (880-883)
  TABLE_FLAGS = 884, // TABLE_* bits
  COL_SPAN = 885, // 0 is 1
  ROW_SPAN = 886, // 0 is 1, 255 to the end of the row group
  BORDER_SPACING_X = 887, // f32 (887-890)
  BORDER_SPACING_Y = 891, // f32 (891-894)

  SPACE_3D = 895, // SPACE_* bits
  PERSPECTIVE = 896, // f32 (896-899), 0 none
  PERSPECTIVE_ORIGIN_X_TYPE = 900, // as TRANSFORM_ORIGIN, when SPACE_ORIGIN is set
  PERSPECTIVE_ORIGIN_Y_TYPE = 901,
  PERSPECTIVE_ORIGIN_X_VALUE = 902, // f32 (902-905)
  PERSPECTIVE_ORIGIN_Y_VALUE = 906, // f32 (906-909)
  TRANSFORM_ORIGIN_Z = 910, // f32 (910-913)
  // </style-keys:offsets>
}

class StateKeys {
  private constructor(
    public readonly w0: number,
    public readonly w1: number,
    public readonly w2: number,
    public readonly w3: number,
  ) {}

  private static flag(n: number): StateKeys {
    const bit = (1 << (n & 31)) | 0;
    switch (n >> 5) {
      case 0:
        return new StateKeys(bit, 0, 0, 0);
      case 1:
        return new StateKeys(0, bit, 0, 0);
      case 2:
        return new StateKeys(0, 0, bit, 0);
      default:
        return new StateKeys(0, 0, 0, bit);
    }
  }

  static readonly NONE = new StateKeys(0, 0, 0, 0);
  // <style-keys:state> generated from tools/scripts/style-keys/style-keys.schema, run `npm run gen:style-keys`
  static readonly DISPLAY = StateKeys.flag(0);
  static readonly POSITION = StateKeys.flag(1);
  static readonly DIRECTION = StateKeys.flag(2);
  static readonly FLEX_DIRECTION = StateKeys.flag(3);
  static readonly FLEX_WRAP = StateKeys.flag(4);
  static readonly OVERFLOW_X = StateKeys.flag(5);
  static readonly OVERFLOW_Y = StateKeys.flag(6);
  static readonly ALIGN_ITEMS = StateKeys.flag(7);
  static readonly ALIGN_SELF = StateKeys.flag(8);
  static readonly ALIGN_CONTENT = StateKeys.flag(9);
  static readonly JUSTIFY_ITEMS = StateKeys.flag(10);
  static readonly JUSTIFY_SELF = StateKeys.flag(11);
  static readonly JUSTIFY_CONTENT = StateKeys.flag(12);
  static readonly INSET = StateKeys.flag(13);
  static readonly MARGIN = StateKeys.flag(14);
  static readonly PADDING = StateKeys.flag(15);
  static readonly BORDER = StateKeys.flag(16);
  static readonly FLEX_GROW = StateKeys.flag(17);
  static readonly FLEX_SHRINK = StateKeys.flag(18);
  static readonly FLEX_BASIS = StateKeys.flag(19);
  static readonly SIZE = StateKeys.flag(20);
  static readonly MIN_SIZE = StateKeys.flag(21);
  static readonly MAX_SIZE = StateKeys.flag(22);
  static readonly GAP = StateKeys.flag(23);
  static readonly ASPECT_RATIO = StateKeys.flag(24);
  static readonly GRID_AUTO_FLOW = StateKeys.flag(25);
  static readonly GRID_COLUMN = StateKeys.flag(26);
  static readonly GRID_ROW = StateKeys.flag(27);
  static readonly SCROLLBAR_WIDTH = StateKeys.flag(28);
  static readonly ALIGN = StateKeys.flag(29);
  static readonly BOX_SIZING = StateKeys.flag(30);
  static readonly OVERFLOW = StateKeys.flag(31);
  static readonly TABLE_PART = StateKeys.flag(32);
  static readonly ITEM_IS_REPLACED = StateKeys.flag(33);
  static readonly DISPLAY_MODE = StateKeys.flag(34);
  static readonly FORCE_INLINE = StateKeys.flag(35);
  static readonly MIN_CONTENT_WIDTH = StateKeys.flag(36);
  static readonly MIN_CONTENT_HEIGHT = StateKeys.flag(37);
  static readonly MAX_CONTENT_WIDTH = StateKeys.flag(38);
  static readonly MAX_CONTENT_HEIGHT = StateKeys.flag(39);
  static readonly BORDER_STYLE = StateKeys.flag(40);
  static readonly BORDER_RADIUS = StateKeys.flag(41);
  static readonly BORDER_COLOR = StateKeys.flag(42);
  static readonly FLOAT = StateKeys.flag(43);
  static readonly CLEAR = StateKeys.flag(44);
  static readonly OBJECT_FIT = StateKeys.flag(45);
  static readonly Z_INDEX = StateKeys.flag(46);
  static readonly LIST_STYLE_POSITION = StateKeys.flag(47);
  static readonly LIST_STYLE_TYPE = StateKeys.flag(48);
  static readonly INVALIDATE_TEXT = StateKeys.flag(49); // Kotlin's INVALIDATE_TEXT is every bit
  static readonly FONT_COLOR = StateKeys.flag(50);
  static readonly DECORATION_LINE = StateKeys.flag(51);
  static readonly DECORATION_COLOR = StateKeys.flag(52);
  static readonly TEXT_ALIGN = StateKeys.flag(53);
  static readonly TEXT_JUSTIFY = StateKeys.flag(54);
  static readonly BACKGROUND_COLOR = StateKeys.flag(55);
  static readonly FONT_SIZE = StateKeys.flag(56);
  static readonly TEXT_TRANSFORM = StateKeys.flag(57);
  static readonly FONT_STYLE = StateKeys.flag(58);
  static readonly FONT_STYLE_SLANT = StateKeys.flag(59);
  static readonly TEXT_WRAP = StateKeys.flag(60);
  static readonly TEXT_OVERFLOW = StateKeys.flag(61);
  static readonly DECORATION_STYLE = StateKeys.flag(62);
  static readonly WHITE_SPACE = StateKeys.flag(63);
  static readonly FONT_WEIGHT = StateKeys.flag(64);
  static readonly LINE_HEIGHT = StateKeys.flag(65);
  static readonly VERTICAL_ALIGN = StateKeys.flag(66);
  static readonly DECORATION_THICKNESS = StateKeys.flag(67);
  static readonly TEXT_SHADOWS = StateKeys.flag(68);
  static readonly FONT_FAMILY = StateKeys.flag(69);
  static readonly LETTER_SPACING = StateKeys.flag(70);
  static readonly FONT_VARIANT_NUMERIC = StateKeys.flag(71);
  static readonly OBJECT_POSITION = StateKeys.flag(72);
  static readonly WRITING_MODE = StateKeys.flag(73);
  static readonly UNICODE_BIDI = StateKeys.flag(74);
  static readonly HYPHENS = StateKeys.flag(75);
  static readonly CARET_COLOR = StateKeys.flag(76);
  static readonly WORD_SPACING = StateKeys.flag(77);
  static readonly FONT_STRETCH = StateKeys.flag(78);
  static readonly TEXT_INDENT = StateKeys.flag(79);
  static readonly LINE_CLAMP = StateKeys.flag(80);
  static readonly TRANSFORM_ORIGIN = StateKeys.flag(81);
  static readonly TEXT_ORIENTATION = StateKeys.flag(82);
  static readonly TEXT_COMBINE_UPRIGHT = StateKeys.flag(83);
  static readonly TEXT_SPACING_TRIM = StateKeys.flag(84);
  static readonly VISIBILITY = StateKeys.flag(85);
  static readonly GRID_LANES_DIRECTION = StateKeys.flag(86);
  static readonly FIT_TOLERANCE = StateKeys.flag(87);
  static readonly ORDER = StateKeys.flag(88);
  static readonly OUTLINE = StateKeys.flag(89);
  static readonly SCROLL_SNAP = StateKeys.flag(90);
  static readonly SPACE_3D = StateKeys.flag(91);
  // </style-keys:state>
}

void StyleKeys.STYLE_BUFFER_SIZE;
void StateKeys.NONE;

// Position mapping contract mirror pinned by tools/testing/position-drift.spec.ts.
class _PositionDriftPin {
  private _raw = 0;
  get position() {
    switch (this._raw) {
      case 0:
        return 'static';
      case 1:
        return 'relative';
      case 2:
        return 'absolute';
      case 3:
        return 'fixed';
      case 4:
        return 'sticky';
      default:
        return 'relative';
    }
  }
  set position(value: string) {
    let position = 0;
    switch (value) {
      case 'static':
        position = 0;
        break;
      case 'relative':
        position = 1;
        break;
      case 'absolute':
        position = 2;
        break;
      case 'fixed':
        position = 3;
        break;
      case 'sticky':
        position = 4;
        break;
    }
    this._raw = position;
  }
}
void _PositionDriftPin;