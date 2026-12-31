package org.nativescript.mason.masonkit

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class FixedSizeTextAndSubtreePruneTest {

  @Test
  fun definiteSizeTypesMatchPointsPercentAndCalcOnly() {
    assertTrue(isDefiniteSizeType(Dimension.Kind.Points.value))
    assertTrue(isDefiniteSizeType(Dimension.Kind.Percent.value))
    assertTrue(isDefiniteSizeType(StyleKeys.CALC_TYPE))

    assertFalse(isDefiniteSizeType(Dimension.Kind.Auto.value))
    assertFalse(isDefiniteSizeType(Dimension.Kind.MinContent.value))
    assertFalse(isDefiniteSizeType(Dimension.Kind.MaxContent.value))
    assertFalse(isDefiniteSizeType(Dimension.Kind.FitContent.value))
    assertFalse(isDefiniteSizeType(Dimension.Kind.FitContentPoints.value))
    assertFalse(isDefiniteSizeType(Dimension.Kind.FitContentPercent.value))
    assertFalse(isDefiniteSizeType(Dimension.Kind.Stretch.value))
    assertFalse(isDefiniteSizeType(Dimension.Kind.Content.value))
  }

  @Test
  fun fixedSizeTextBoxRequiresDefiniteWidthHeightAndNoParentTextHost() {
    val pts = Dimension.Kind.Points.value
    val pct = Dimension.Kind.Percent.value
    val calc = StyleKeys.CALC_TYPE
    val auto = Dimension.Kind.Auto.value

    assertTrue(isFixedSizeTextBox(pts, pts, hasParentTextHost = false))
    assertTrue(isFixedSizeTextBox(pct, pts, hasParentTextHost = false))
    assertTrue(isFixedSizeTextBox(calc, pct, hasParentTextHost = false))

    // Flattened inside a parent TextContainer must never skip parent invalidation.
    assertFalse(isFixedSizeTextBox(pts, pts, hasParentTextHost = true))
    assertFalse(isFixedSizeTextBox(pct, calc, hasParentTextHost = true))

    // Either axis auto/intrinsic requires layout invalidation.
    assertFalse(isFixedSizeTextBox(auto, pts, hasParentTextHost = false))
    assertFalse(isFixedSizeTextBox(pts, auto, hasParentTextHost = false))
    assertFalse(isFixedSizeTextBox(auto, auto, hasParentTextHost = false))
    assertFalse(isFixedSizeTextBox(Dimension.Kind.MaxContent.value, pts, hasParentTextHost = false))
  }

  @Test
  fun cleanSubtreePruningGuardsEverySafetyCondition() {
    fun prune(
      isRoot: Boolean = false,
      isPlainContainer: Boolean = true,
      subtreeDirty: Boolean = false,
      sameTreeSlot: Boolean = true,
      skipMeasureAndLayout: Boolean = true,
      sameContentSize: Boolean = true,
      sameChildCount: Boolean = true,
      hasOffset: Boolean = false,
      hasSpecialDescendant: Boolean = false,
      isSpecialNode: Boolean = false,
      hasAdjacentFloat: Boolean = false
    ) = canPruneCleanSubtree(
      isRoot = isRoot,
      isPlainContainer = isPlainContainer,
      subtreeDirty = subtreeDirty,
      sameTreeSlot = sameTreeSlot,
      skipMeasureAndLayout = skipMeasureAndLayout,
      sameContentSize = sameContentSize,
      sameChildCount = sameChildCount,
      hasOffset = hasOffset,
      hasSpecialDescendant = hasSpecialDescendant,
      isSpecialNode = isSpecialNode,
      hasAdjacentFloat = hasAdjacentFloat
    )

    assertTrue(prune())

    // Every single guard must independently disable pruning.
    assertFalse(prune(isRoot = true))
    assertFalse(prune(isPlainContainer = false))
    assertFalse(prune(subtreeDirty = true))
    assertFalse(prune(sameTreeSlot = false))
    assertFalse(prune(skipMeasureAndLayout = false))
    assertFalse(prune(sameContentSize = false))
    assertFalse(prune(sameChildCount = false))
    assertFalse(prune(hasOffset = true))
    assertFalse(prune(hasSpecialDescendant = true))
    assertFalse(prune(isSpecialNode = true))
    assertFalse(prune(hasAdjacentFloat = true))
  }
}
