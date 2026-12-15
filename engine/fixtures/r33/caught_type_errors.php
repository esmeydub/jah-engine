<?php
interface I {}
interface J {}
class Partial implements I {}
function needsArray(array $value): void {}
function needsObject(object $value): void {}
function needsBoth(I&J $value): void {}
function needsTrue(true $value): void {}
function needsFalse(false $value): void {}
function needsNumber(int|float $value): void {}
try { needsArray(1); } catch (TypeError $error) { echo "array\n"; }
try { needsObject(null); } catch (TypeError $error) { echo "object\n"; }
try { needsBoth(new Partial()); } catch (TypeError $error) { echo "intersection\n"; }
try { needsTrue(1); } catch (TypeError $error) { echo "true\n"; }
try { needsFalse(0); } catch (TypeError $error) { echo "false\n"; }
try { needsNumber([]); } catch (TypeError $error) { echo "union\n"; }
