<?php
namespace N {
    use Vendor\First as Alias;
    echo Alias::class, '|';
}
namespace N {
    echo Alias::class, '|';
    use Vendor\Second as Alias;
    echo Alias::class, '|', __NAMESPACE__, "\n";
}
namespace {
    echo __NAMESPACE__, '|', Foo::class, "\n";
}
