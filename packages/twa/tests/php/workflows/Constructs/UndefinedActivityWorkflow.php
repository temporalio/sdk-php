<?php

declare(strict_types=1);

namespace App\Constructs;

use App\Branches\ShopActivity;
use Temporal\Activity\ActivityOptions;
use Temporal\Internal\Workflow\ActivityProxy;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UndefinedActivityWorkflow
{
    private ActivityProxy $stub;

    public function __construct()
    {
        $this->stub = Workflow::newActivityStub(ShopActivity::class, ActivityOptions::new()->withStartToCloseTimeout(5));
    }

    #[WorkflowMethod('UndefinedActivity')]
    public function run()
    {
        yield $this->stub->undefined('a');

        return true;
    }
}
