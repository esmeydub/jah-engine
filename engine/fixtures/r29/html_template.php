<?php $show=true; $items=["A","B"]; ?>
<section><?php if($show): ?>
<ul><?php foreach($items as $v): ?><li><?= $v ?></li><?php endforeach; ?></ul>
<?php else: ?>Hidden<?php endif; ?></section>
