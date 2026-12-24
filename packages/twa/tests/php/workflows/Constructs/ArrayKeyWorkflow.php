<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ArrayKeyWorkflow
{
    #[WorkflowMethod('ArrayKey')]
    public function run(int $amount)
    {
        yield Workflow::timer(1);
        $map = ['b' => 1, 'a' => $amount, 'C' => 3];
        ksort($map);
        $list = [10 => 'x', 9 => 'y', -1 => 'z'];
        krsort($list);
        $empty = [];
        $queue = ['first', 'second'];
        $count = 0;
        while (($key = array_key_first($queue)) !== null) {
            unset($queue[$key]);
            $count++;
        }

        return [
            [$map, $list, array_keys($map), array_key_first($list)],
            [array_key_last($map), array_key_last($list), array_key_first($empty), array_key_last($empty), $count],
            [array_is_list($map), array_is_list($list), array_is_list($empty), array_is_list(['a', 'b']), array_is_list([1 => 'a']), array_is_list(['0' => 'a'])],
        ];
    }
}
