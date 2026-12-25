<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ForwardGotoWorkflow
{
    #[WorkflowMethod('ForwardGoto')]
    public function run(int $limit)
    {
                https://temporal.io
                $steps = [];
                foreach ([1, 2, 3] as $value) {
                    yield Workflow::timer($value);
                    if ($value === $limit) {
                        goto done;
                    }
                    $steps[] = $value;
                }
                $steps[] = 'all';

                done:

                return $steps;
    }
}
