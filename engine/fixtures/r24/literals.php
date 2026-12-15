<?php
namespace Demo\Sample;
echo Missing::class, '|', \GlobalName::class, '|', namespace\Rel::class, '|', __NAMESPACE__, "\n";
use Vendor\Thing as Alias;
echo Alias::class, '|', Alias\Nested::class, '|', missing::class, "\n";
function labels($a=Alias::class,$b=__NAMESPACE__) { echo $a, '|', $b, "\n"; }
labels();
