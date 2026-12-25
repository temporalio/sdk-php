<?php
namespace First;

use Folder\Name as Other;
use Folder\{function one, const TWO, Three};
use function Folder\{four, five};
use function Folder\six, Folder\seven;

const LIMIT = 10;

if ($a) {
} elseif ($b) {
} else {
}
if ($a):
elseif ($b):
else:
endif;
switch ($a) {
    case 1:
        break;
    default;
}
switch ($a):
    case 1:
endswitch;
while ($a) {
    continue;
}
while ($a):
endwhile;
do {
} while ($a);
for ($i = 0; $i < 3; $i++) {
}
for (;;):
    break;
endfor;
foreach ($a as $value) {
}
foreach ($a as $key => $value):
endforeach;
try {
    goto end;
} catch (Other|Three $error) {
} finally {
}
end:

function work(): \Generator
{
    global $a;
    static $b, $c = 1;
    yield;
    yield 1;
    yield 'k' => 1;
    yield from [];

    return 1;
}

__halt_compiler();
