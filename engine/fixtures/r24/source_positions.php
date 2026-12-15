<?php
namespace Trace\Source;
use Vendor\Thing as Alias;
function line_and_name($line=__LINE__, $name=Alias::class) {
    echo $line, '|', $name, '|', __LINE__, '|', __NAMESPACE__, "\n";
}
line_and_name();
echo __LINE__, "\n";
