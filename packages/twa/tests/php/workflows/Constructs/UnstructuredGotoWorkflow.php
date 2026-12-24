<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnstructuredGotoWorkflow
{
    #[WorkflowMethod('UnstructuredGoto')]
    public function run()
    {
                $value = 1;
                goto inside;
                if ($value === 1) {
                    inside:
                    $value = 2;
                }

                return $value;
    }
}
