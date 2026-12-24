<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class KnownCoalesceWorkflow
{
    private $order = null;

    #[SignalMethod]
    public function replace()
    {
        $this->order = yield Shop::activities()->order();
    }

    #[WorkflowMethod]
    public function run()
    {
        yield Shop::activities()->label();

        return $this->order ?? yield Shop::activities()->order();
    }
}
