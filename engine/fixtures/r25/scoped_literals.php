<?php
namespace Library { class Base {} }
namespace Demo {
    use Library\Base as Imported;
    class Child extends Imported {
        public $own=self::class;
        public $parent=parent::class;
        public function labels($a=self::class,$b=parent::class){echo $a,'|',$b,'|',self::class,'|',parent::class,"\n";}
    }
    $o=new Child;
    echo $o->own,'|',$o->parent,"\n";
    $o->labels();
}
