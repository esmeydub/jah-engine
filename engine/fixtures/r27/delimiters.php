<?php
$a = [<<<END
END_more
end
END, <<<'RAW'
?> <?php $x
RAW];
echo $a[0], "|", $a[1], "\n";
echo (<<<X
part
X . "-tail"),"\n";
