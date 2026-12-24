<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class KnownSwitchWorkflow
{
    private $label = 'open';

    #[SignalMethod]
    public function rename()
    {
        $this->label = yield Shop::activities()->order();
    }

    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        switch ($this->label) {
            case 'paid':
                yield $shop->ship();
                break;
            case 'open':
                yield $shop->refund();
                break;
            default:
                yield $shop->label();
        }
    }
}
