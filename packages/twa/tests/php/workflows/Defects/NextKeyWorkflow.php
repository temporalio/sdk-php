<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NextKeyWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $text = ['x' => 1];
        $text[] = 2;
        $gap = [5 => 'a', 2 => 'b'];
        $gap[] = 'c';
        $list = [0, 1, 2];
        \array_pop($list);
        $list[] = 'c';

        return [$text, $gap, $list];
    }
}
