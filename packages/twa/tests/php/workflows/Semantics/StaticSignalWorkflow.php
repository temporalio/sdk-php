<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

abstract class StaticSignal
{
    protected const SIGNAL = 'base';

    protected int $seen = 0;

    protected function listen(): void
    {
        Workflow::registerSignal(static::SIGNAL, function (int $value) {
            $this->seen = $value;
        });
    }
}

#[WorkflowInterface]
final class StaticSignalWorkflow extends StaticSignal
{
    protected const SIGNAL = 'child';

    #[WorkflowMethod]
    public function run()
    {
        $this->listen();
        yield Workflow::await(fn() => $this->seen > 0);

        return $this->seen;
    }
}
