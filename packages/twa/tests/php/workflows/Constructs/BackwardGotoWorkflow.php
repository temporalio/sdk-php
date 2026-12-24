<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class BackwardGotoWorkflow
{
    #[WorkflowMethod('BackwardGoto')]
    public function run(int $limit)
    {
                $steps = [];
                $count = 0;

                again:

                yield Workflow::timer(1);
                while (true) {
                    $count++;
                    switch ($count) {
                        case 1:
                            goto again;
                        case 2:
                            break 2;
                        default:
                            $steps[] = "default $count";
                            if ($count > 6) {
                                break 2;
                            }
                            continue 2;
                    }
                }
                $steps[] = $count;
                try {
                    if ($count < $limit) {
                        $count = 5;
                        goto again;
                    }
                } finally {
                    $steps[] = 'finally';
                }

                return $steps;
    }
}
