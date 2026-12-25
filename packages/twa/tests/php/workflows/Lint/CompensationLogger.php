<?php

declare(strict_types=1);

namespace App\Lint;

use App\Lint\Helper\Logger;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CompensationLogger
{
    #[WorkflowMethod]
    public function run(): \Generator
    {
        $saga = new Workflow\Saga();
        $saga->addCompensation(function () {
            (new Logger())->debug('compensation');
        });
        yield $saga->compensate();
    }
}
