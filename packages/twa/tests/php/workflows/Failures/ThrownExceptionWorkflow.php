<?php

declare(strict_types=1);

namespace App\Failures;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ThrownExceptionWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        throw new ReservationException('card');
    }
}
