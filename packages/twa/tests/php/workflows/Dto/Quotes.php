<?php

declare(strict_types=1);

namespace App\Dto;

use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityMethod;

#[ActivityInterface]
interface Quotes
{
    #[ActivityMethod('quote')]
    public function quote(string $account): Revision;
}
