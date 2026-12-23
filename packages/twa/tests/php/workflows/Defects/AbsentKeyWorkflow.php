<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AbsentKeyWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $texts = ['x'];
        $numbers = [3, 7];

        return [
            'v' . $texts[3],
            "v{$texts[3]}",
            'v' . \array_merge([2 => 'x'])[2],
            -$numbers[3],
            ['' => 4][$texts[3]],
            \sprintf('%s|%d', $texts[3], $numbers[3]),
            $numbers[3],
            $numbers[1],
        ];
    }
}
