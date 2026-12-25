<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ArrayKeysWorkflow
{
    #[WorkflowMethod('ArrayKeys')]
    public function run()
    {
        $items = ['1' => 'a', 'x' => 'b'];
        $items[1] = 'c';
        $named = ['x' => 1, 7 => 2, 'y' => 3];
        $first = \array_shift($named);

        return [
            \count($items),
            \array_keys($items),
            $first,
            \array_keys($named),
            \array_keys(\array_slice(['a' => 1, 5 => 2, 'b' => 3], 0, -1)),
            \array_slice([1, 2, 3], -2, 1),
        ];
    }
}
