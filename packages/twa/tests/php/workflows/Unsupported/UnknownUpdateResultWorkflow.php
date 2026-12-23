<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\UpdateMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownUpdateResultWorkflow
{
    private bool $charged = false;

    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::await(fn() => $this->charged);
    }

    #[UpdateMethod]
    public function charge()
    {
        $this->charged = true;

        return Workflow::getInfo()->searchAttributes['charge'];
    }
}
