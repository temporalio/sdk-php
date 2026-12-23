<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownReceiverWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $payments = Workflow::getInfo()->searchAttributes['payments'];
        $payments->charge();

        return 'charged';
    }
}
