<?php
$module = './fragmento.inc';
$boot = './boot_once_r111.inc';
$total = 0;
$bootCount = 0;
for ($i = 0; $i < 400; ++$i) {
    require_once $boot;
    $total += include $module;
}
echo $total + $bootCount;
