<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class OutsideEffectWorkflow
{
    #[WorkflowMethod('OutsideEffect')]
    public function run()
    {
        \file_put_contents('php://stderr', 'done');

        return 'done';
    }
}
