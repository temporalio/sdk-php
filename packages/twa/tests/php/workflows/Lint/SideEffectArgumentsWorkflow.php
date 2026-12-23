<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SideEffectArgumentsWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        yield \Temporal\Workflow::sideEffect(fn() => rand());
        yield \Temporal\Workflow::sideEffect(function () { return microtime(); });
        yield \Temporal\Workflow::sideEffect($this->build(time()));
        yield \Temporal\Workflow::sideEffect(value: fn() => rand(), options: $this->options(hrtime()));
    }

    private function build(int $time): callable
    {
        $zone = getenv('TZ');
        return fn() => [$zone, $time];
    }

    private function options(array $time)
    {
        return null;
    }
}
