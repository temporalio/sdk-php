<?php

declare(strict_types=1);

namespace App\Callables;

use App\Real\ShopActivity;
use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ChangedOptionsWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return yield $this->stub(ActivityOptions::new()->withStartToCloseTimeout(5))->deploy();
    }

    private function stub(ActivityOptions $options): object
    {
        $options = $options->withActivityId('changed');

        return Workflow::newActivityStub(ShopActivity::class, $options);
    }
}
