<?php
function accept(MissingClass $value): void {}
try { accept(1); } catch (TypeError $error) { echo "unknown class rejected\n"; }
