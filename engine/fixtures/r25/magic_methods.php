<?php
namespace Demo;
class Base {
    public $label=__CLASS__;
    public $none=__METHOD__;
    public function Show($a=__METHOD__,$b=__FUNCTION__){echo $a,'|',$b,'|',__CLASS__,'|',__NAMESPACE__,"\n";}
    public static function Label(){return __METHOD__;}
}
class Child extends Base {}
$o=new Child;
echo $o->label,'|',$o->none,"\n";
$o->Show(); echo Child::Label(),"\n";
