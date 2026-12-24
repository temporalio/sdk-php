<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
class DynamicPropertyWorkflow
{
    public function __construct()
    {
        $this->hello = Workflow::newActivityStub(HelloActivities::class, ActivityOptions::new()->withStartToCloseTimeout(5));
        $this->name = 'Ann';
    }

    #[WorkflowMethod('DynamicProperty')]
    public function run()
    {
        return yield $this->hello->compose($this->name);
    }
}
