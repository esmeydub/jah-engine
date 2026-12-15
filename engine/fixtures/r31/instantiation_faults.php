<?php
abstract class A{} interface I{} function side(){echo "SIDE";return 1;} try{$a=new A(side());}catch(Error $e){echo $e->getMessage(),"\n";} try{$b=new I;}catch(Error $e){echo $e->getMessage(),"\n";} echo "done";
