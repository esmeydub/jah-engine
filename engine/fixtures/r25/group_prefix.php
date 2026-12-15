<?php
namespace App;
use Vendor\Root\{Leaf as Alias, Nested\Thing};
echo Alias\Inner::class,'|',Thing::class,'|',\GlobalName::class,"\n";
