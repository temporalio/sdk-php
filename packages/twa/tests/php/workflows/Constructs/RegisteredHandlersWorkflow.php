<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RegisteredHandlersWorkflow
{
    private const PICK = 'pick';

    private int $total = 0;

    public function __construct()
    {
        Workflow::registerSignal(self::PICK, [$this, 'pick']);
        Workflow::registerQuery('total', fn() => $this->total);
    }

    #[WorkflowMethod('RegisteredHandlers')]
    public function run()
    {
        Workflow::registerSignal('add', function (int $value) {
            yield Workflow::timer($value);
            $this->total += $value;
        });
        Workflow::registerUpdate('set', fn(int $value) => $this->total = $value, $this->accept(...));
        yield Workflow::await(fn() => $this->total > 1);

        return $this->total;
    }

    public function pick(int $value): void
    {
        $this->total += $value;
    }

    private function accept(int $value): void
    {
        if ($value > 5) {
            throw new \InvalidArgumentException('large');
        }
    }
}
