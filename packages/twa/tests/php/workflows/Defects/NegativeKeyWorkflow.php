<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NegativeKeyWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $values = [-5 => 'a'];
        $values[] = 'b';

        return $values;
    }
}
