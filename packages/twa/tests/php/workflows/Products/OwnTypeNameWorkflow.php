<?php

declare(strict_types=1);

namespace App\Products;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class OwnTypeNameWorkflow
{
    #[WorkflowMethod('Paged')]
    public function run(int $page)
    {
        yield Workflow::executeActivity('process', [$page], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');

        return yield Workflow::continueAsNew(Workflow::getInfo()->type->name, [$page + 1]);
    }
}
