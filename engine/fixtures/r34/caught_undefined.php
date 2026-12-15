<?php
try { echo NO_BARE; } catch (Error $error) { echo $error->getMessage(), "\n"; }
try { constant('NO_DYNAMIC'); } catch (Error $error) { echo $error->getMessage(), "\n"; }
var_dump(defined('NO_DYNAMIC'));
