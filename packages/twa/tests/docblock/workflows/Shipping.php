<?php

declare(strict_types=1);

namespace Shop;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
interface Shipping
{
    #[WorkflowMethod('Ship')]
    public function ship(int $amount): string;
}
