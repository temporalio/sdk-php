<?php

declare(strict_types=1);

namespace Greetings;

use Temporal\Workflow\QueryMethod;
use Temporal\Workflow\ReturnType;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
interface Ceremony
{
    #[WorkflowMethod]
    #[ReturnType('int')]
    public function hold(string $name, string $place = 'hall'): \Generator;

    #[SignalMethod('guest')]
    public function invite(string $name, string $table = 'main'): void;

    #[QueryMethod]
    public function guests(): int;
}
