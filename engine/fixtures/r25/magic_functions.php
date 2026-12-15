<?php
namespace Demo\N;
function Test($a=__FUNCTION__,$b=__METHOD__){echo $a,'|',$b,'|',__CLASS__,'|',__TRAIT__,"\n";}
function Other(){echo __FUNCTION__,'|',__METHOD__,"\n";}
Test(); Other();
echo __FUNCTION__,'|',__METHOD__,'|',__CLASS__,'|',__NAMESPACE__,"\n";
