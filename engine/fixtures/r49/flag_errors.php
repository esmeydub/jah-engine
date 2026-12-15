<?php
echo 'before|';try{print_r('not emitted',[]);}catch(TypeError $e){echo $e->getMessage(),'|';}try{print_r('not emitted',new stdClass());}catch(TypeError $e){echo $e->getMessage(),'|';}echo 'after';
