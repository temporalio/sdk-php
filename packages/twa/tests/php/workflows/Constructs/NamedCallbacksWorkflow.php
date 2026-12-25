<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NamedCallbacksWorkflow
{
    #[WorkflowMethod('NamedCallbacks')]
    public function run()
    {
        $one = yield Workflow::timer(1)->then([$this, 'one'])->then([self::class, 'next'])->then(self::next(...));
        $two = yield Workflow::async([$this, 'wait']);
        $three = yield Workflow::async($this->wait(...));

        return [$one, $two, $three];
    }

    public function one(): int
    {
        return 1;
    }

    public static function next($value)
    {
        return $value + 1;
    }

    public function wait()
    {
        yield Workflow::timer(2);

        return 5;
    }
}
