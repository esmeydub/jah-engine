<?php
namespace Origin { const ITEM = 41; }
namespace Consumer { use const Origin\ITEM as Alias; echo Alias, '|', \Origin\ITEM, "\n"; }
