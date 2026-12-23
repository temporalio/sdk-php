<?php

declare(strict_types=1);

namespace App\Dto;

use Temporal\Internal\Marshaller\Meta\Marshal;

final class Marked
{
    #[Marshal(name: 'mark')]
    public string $label;
}
