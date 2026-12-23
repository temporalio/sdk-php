<?php

declare(strict_types=1);

namespace App\Query;

use App\Run\Basket;
use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\QueryMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class EffectWorkflow
{
    private int $count = 0;

    #[WorkflowMethod('Effect')]
    public function run(): \Generator
    {
        yield Workflow::timer(1);

        return $this->count;
    }

    #[QueryMethod('command')]
    public function command(): int
    {
        Workflow::executeActivity('a', [], ActivityOptions::new()->withStartToCloseTimeout(5));

        return $this->count;
    }

    #[QueryMethod('yields')]
    public function yields(): \Generator
    {
        yield Workflow::timer(1);

        return $this->count;
    }

    #[QueryMethod('writes')]
    public function writes(): int
    {
        ++$this->count;

        return $this->count;
    }

    #[QueryMethod('basket')]
    public function basket(Basket $basket): string
    {
        return $basket->owner;
    }
}
