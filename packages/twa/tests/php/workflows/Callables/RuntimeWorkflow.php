<?php

declare(strict_types=1);

namespace App\Callables;

use App\Real\ShopActivity;
use Temporal\Activity\ActivityOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RuntimeWorkflow
{
    private object $activities;

    private Runtime $runtime;

    public function __construct()
    {
        $this->runtime = new Runtime();
        $this->activities = $this->runtime->stub(ShopActivity::class, ActivityOptions::new()->withStartToCloseTimeout(5));
    }

    #[WorkflowMethod]
    public function run()
    {
        yield $this->runtime->timer(1);

        return yield $this->activities->deploy();
    }
}
