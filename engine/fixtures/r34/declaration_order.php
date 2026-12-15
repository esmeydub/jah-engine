<?php
try { echo FUTURE; } catch (Error $error) { echo $error->getMessage(), "\n"; }
const FUTURE = 9;
echo FUTURE, "\n";
